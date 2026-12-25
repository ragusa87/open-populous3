//! Where the panel is and what it leaves to the map: the original's panel a strip on the left, ours a bar along the
//! bottom. Whatever is centred on the map, or asks if the pointer is on it, reads `PanelArea`.

use super::PanelLook;
use bevy::prelude::*;

/// Our bar's height (`--no-original`), logical pixels.
pub const BAR_HEIGHT: f32 = 152.0;
/// How far our minimap stands out over the bar.
pub const MINIMAP_ABOVE: f32 = 34.0;
/// The narrowest view with the bar at its full size; under it the whole bar shrinks, down to `SMALLEST`.
const FULL_WIDTH: f32 = 1200.0;
const SMALLEST: f32 = 0.6;
/// The original panel's width, a share of the view's height (rev/ui.md "Side panel": 100 of 640 wide, which at
/// 4:3 is 100 of 480 high; ours by the height on any window so its boxes keep their shape).
pub const ORIGINAL_SHARE: f32 = 100.0 / 480.0;

/// The view and the panel's share of it now, logical pixels.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PanelArea {
    pub view: Vec2,
    /// Its width at the left of the view (the original's).
    pub left: f32,
    /// Its height at the bottom (ours).
    pub bottom: f32,
    /// How much our bar is shrunk to fit the view, 1 at full size.
    pub scale: f32,
}

impl Default for PanelArea {
    fn default() -> Self {
        PanelArea::of(PanelLook::Ours, Vec2::new(1280.0, 720.0))
    }
}

impl PanelArea {
    pub fn of(look: PanelLook, view: Vec2) -> Self {
        let scale = match look {
            PanelLook::Ours => (view.x / FULL_WIDTH).clamp(SMALLEST, 1.0),
            PanelLook::Original => 1.0,
        };
        let (left, bottom) = match look {
            PanelLook::Ours => (0.0, (BAR_HEIGHT * scale).round()),
            PanelLook::Original => ((view.y * ORIGINAL_SHARE).round(), 0.0),
        };
        PanelArea {
            view,
            left,
            bottom,
            scale,
        }
    }

    /// The part of the view left to the map.
    pub fn map(&self) -> Rect {
        Rect::new(self.left, 0.0, self.view.x, self.view.y - self.bottom)
    }

    /// Whether `p` (view pixels) is off the panel; past the view's other edges still counts as the map.
    pub fn on_map(&self, p: Vec2) -> bool {
        p.x > self.left && (self.bottom == 0.0 || p.y < self.view.y - self.bottom)
    }

    /// The panel's middle: where things fly to when their button is not laid out.
    pub fn middle(&self) -> Vec2 {
        if self.bottom > 0.0 {
            Vec2::new(self.view.x / 2.0, self.view.y - self.bottom / 2.0)
        } else {
            Vec2::new(self.left / 2.0, self.view.y / 2.0)
        }
    }

    /// What messages land on: the bottom of the view, or our minimap's top.
    fn floor(&self) -> f32 {
        if self.bottom > 0.0 {
            self.bottom + MINIMAP_ABOVE * self.scale
        } else {
            0.0
        }
    }
}

/// A node kept this many pixels right of the original's panel (its `left`).
#[derive(Component, Clone, Copy)]
pub struct RightOfPanel(pub f32);

/// Our bar itself, laid out at its full size then shrunk to the view's width (`PanelArea::scale`).
#[derive(Component)]
pub struct Bar;

/// The bar's layout width, and the move bringing it back to the view's bottom left once shrunk about its centre.
fn shrunk(area: &PanelArea) -> (f32, Vec2) {
    let width = area.view.x / area.scale;
    let lost = Vec2::new(width, BAR_HEIGHT) * (1.0 - area.scale) / 2.0;
    (width, Vec2::new(-lost.x, lost.y))
}

fn fit_bar(area: Res<PanelArea>, mut bars: Query<(&mut Node, &mut UiTransform), With<Bar>>) {
    for (mut node, mut transform) in &mut bars {
        let (width, back) = shrunk(&area);
        if node.width != px(width) {
            node.width = px(width);
        }
        transform.set_if_neq(UiTransform {
            translation: Val2::px(back.x, back.y),
            scale: Vec2::splat(area.scale),
            ..UiTransform::IDENTITY
        });
    }
}

/// A node kept over our bar.
#[derive(Component, Clone, Copy)]
pub enum AbovePanel {
    /// Its bottom edge, this many pixels over the bar.
    Bottom(f32),
    /// Its bottom edge, this many pixels over the bar and the minimap standing out of it.
    Clear(f32),
    /// A column as high as the view, lifted whole until its foot is clear of the bar and its minimap.
    Column,
}

pub struct AreaPlugin;

impl Plugin for AreaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PanelArea>()
            .add_systems(PreUpdate, (track, (place, fit_bar)).chain());
    }
}

/// From the game camera's view, not the window: a headless shot has none, only its image.
fn track(
    look: Res<PanelLook>,
    cams: Query<&Camera, With<crate::camera::GameCamera>>,
    mut area: ResMut<PanelArea>,
) {
    if let Some(view) = cams.iter().next().and_then(Camera::logical_viewport_size) {
        area.set_if_neq(PanelArea::of(*look, view));
    }
}

#[allow(clippy::type_complexity)]
fn place(
    area: Res<PanelArea>,
    mut nodes: Query<
        (Option<&RightOfPanel>, Option<&AbovePanel>, &mut Node),
        Or<(With<RightOfPanel>, With<AbovePanel>)>,
    >,
) {
    for (right, above, mut node) in &mut nodes {
        if let Some(offset) = right {
            let left = px(area.left + offset.0);
            if node.left != left {
                node.left = left;
            }
        }
        match above {
            Some(AbovePanel::Bottom(offset) | AbovePanel::Clear(offset)) => {
                let bar = match above {
                    Some(AbovePanel::Clear(_)) => area.floor(),
                    _ => area.bottom,
                };
                let bottom = px(bar + offset);
                if node.bottom != bottom {
                    node.bottom = bottom;
                }
            }
            Some(AbovePanel::Column) => {
                let top = px(-area.floor());
                if node.top != top {
                    node.top = top;
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_panel_is_a_share_of_the_view_s_height() {
        let left = |w, h| PanelArea::of(PanelLook::Original, Vec2::new(w, h)).left;
        assert_eq!(left(640.0, 480.0), 100.0, "640x480: the original's");
        assert_eq!(left(1280.0, 720.0), 150.0, "1280x720: not stretched to 200");
        assert_eq!(left(1280.0, 1024.0), 213.0);
    }

    #[test]
    fn the_original_leaves_the_map_its_right_part() {
        let a = PanelArea::of(PanelLook::Original, Vec2::new(640.0, 480.0));
        assert_eq!(a.map(), Rect::new(100.0, 0.0, 640.0, 480.0));
        assert!(a.on_map(Vec2::new(101.0, 479.0)) && !a.on_map(Vec2::new(100.0, 10.0)));
        assert_eq!(a.middle(), Vec2::new(50.0, 240.0));
        assert_eq!(a.floor(), 0.0);
    }

    #[test]
    fn ours_leaves_the_map_the_part_over_the_bar() {
        let a = PanelArea::of(PanelLook::Ours, Vec2::new(1280.0, 720.0));
        assert_eq!(a.map(), Rect::new(0.0, 0.0, 1280.0, 720.0 - BAR_HEIGHT));
        assert!(a.on_map(Vec2::new(5.0, 500.0)) && !a.on_map(Vec2::new(5.0, 700.0)));
        assert!(!a.on_map(a.middle()));
    }

    #[test]
    fn our_bar_shrinks_with_a_narrow_view_and_keeps_its_corner() {
        let full = PanelArea::of(PanelLook::Ours, Vec2::new(1920.0, 1080.0));
        assert_eq!((full.scale, shrunk(&full)), (1.0, (1920.0, Vec2::ZERO)));
        let a = PanelArea::of(PanelLook::Ours, Vec2::new(900.0, 600.0));
        assert_eq!((a.scale, a.bottom), (0.75, 114.0));
        let (width, back) = shrunk(&a);
        assert_eq!(width, 1200.0);
        let centre = Vec2::new(width / 2.0, 600.0 - BAR_HEIGHT / 2.0) + back;
        let half = Vec2::new(width, BAR_HEIGHT) * a.scale / 2.0;
        assert_eq!(centre - half, Vec2::new(0.0, 600.0 - a.bottom));
        assert_eq!(centre + half, Vec2::new(900.0, 600.0));
    }
}
