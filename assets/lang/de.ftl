# Die Texte unserer eigenen Oberfläche (docs/specs/language.md "Our own texts"), nach en.ftl.

## Menus

yes = Ja
no = Nein
back = Zurück
continue = Fortsetzen
saves-newer = Neuere Spielstände...
saves-older = Ältere Spielstände...
new-game = Neues Spiel
tutorial = Einführung
load-game = Spiel laden
sandbox = Sandkasten
options = Optionen
credits = Mitwirkende
quit = Beenden
random-island = Zufallsinsel
paused = Pause
shortcuts = Tastenbelegung
ask-leave = Dieses Spiel verlassen?
ask-restart = Dieses Spiel neu starten?
ask-quit = Beenden?
ask-quick-load = Den Schnellspeicherstand laden?
ask-tutorial = Zum ersten Mal hier? Die Einführung spielen?
save-game = Spiel speichern
delete-save-title = Spielstand löschen
ask-overwrite = Diesen Spielstand überschreiben?
ask-delete = Diesen Spielstand löschen?
name-save = Spielstand benennen
notice-title = Bevor es losgeht
tab-sound = Ton
tab-game = Spiel
sandbox-walk = Gehen
sandbox-units = Einheiten
sandbox-buildings = Gebäude
sandbox-worship = Anbetung
sandbox-spells = Zauber
sandbox-vehicles = Fahrzeuge
sandbox-bridge = Brücke
sandbox-whirlwind = Wirbelsturm
resume = Weiterspielen
restart = Neu starten
main-menu = Hauptmenü
volume-master = Gesamt
volume-music = Musik
volume-fx = Effekte
mute-all = Alles stumm
game-speed = Spieltempo
dev-mode = Entwicklermodus
health-bars = Lebensbalken
tooltips = Hinweise
autosave = Automatisch speichern
language = Sprache
no-saves = Keine Spielstände
delete-save = Spielstand löschen...
new-save = Neuer Spielstand...
save = Speichern
on = an
off = aus
audio-off-flag = Tonausgabe aus (--mute)
audio-off = Tonausgabe aus
levels-shown = Anzeigen: { $which }
save-over = { $save } überschreiben
credits-lines =
    POP: Priestess Of Plenty, von seinen Mitwirkenden
    Code: AGPL-3.0-or-later
    Figuren, Bäume: Quaternius, CC0 1.0
    Gebäude, Level: POP: Priestess Of Plenty contributors, CC0 1.0
    Meer, Wolken, Holzstapel: POP: Priestess Of Plenty contributors, CC0 1.0
    Menübild, Symbole der Leiste: POP: Priestess Of Plenty contributors, LGPL-2.1
    Schrift: Fira Mono von Mozilla, OFL 1.1
    Gebaut mit Bevy und Rust
    Ein Fanprojekt, ohne Verbindung zu den Machern des Originals
    Die Dateien des Originals werden nur aus deiner eigenen Installation gelesen
    Vollständige Liste: assets/CREDITS.md
thank-you = Danke fürs Spielen
notice-own = Dieses Spiel ist eine Portierung der Populous-Engine. Um es zu spielen, solltest du das Original besitzen.
notice-fan = Ein Fanprojekt, weder verbunden mit Bullfrog oder Electronic Arts, denen Populous gehört, noch von ihnen unterstützt. Es enthält keine Dateien des Originals.
notice-shop = Hier kannst du das Original kaufen:
new-game-hint = Beginne eine neue Reise als Gott
tutorial-hint = Lerne die Grundlagen des Gottseins
load-game-hint = Kehre in eine gespeicherte Welt zurück
sandbox-hint = Baue und probiere frei aus
shortcuts-dev = Tastenbelegung (Entwicklermodus)
shortcuts-original = Tastenbelegung (Tasten des Originals)
not-affiliated = Ohne Verbindung zu Bullfrog oder EA
key-up-down = Auf/Ab
key-navigate = Bewegen
key-left-right = Links/Rechts
key-change = Ändern
key-enter = Eingabe
key-select = Wählen
key-esc = Esc
no-save-picked = Kein Spielstand gewählt
no-save = Kein Spielstand
cannot-delete = Löschen nicht möglich: { $why }
type-a-name = Gib einen Namen ein (Buchstaben, Ziffern, Leerzeichen, - oder _)
no-place-to-save = Kein Ort zum Speichern
no-browser = Der Browser lässt sich nicht öffnen: { $why }

## Levels

level-custom = eigenes
level-won = gewonnen
filter-all = Alle
filter-original = Original
filter-custom = Eigene
level = Level { $n }

## Saved games

quick-save = Schnellspeicherstand
save-unreadable = unlesbar
save-old = alte Version
save-newer = neuere Version
save-not = kein Spielstand
save-damaged = beschädigt
game-saved = Spiel gespeichert
game-loaded = Spiel geladen
cannot-read-save = Spielstand nicht lesbar: { $why }
cannot-load = Laden nicht möglich: { $why }
cannot-save = Speichern nicht möglich: { $why }

## The end of a match, the status screen, the state of the game

victory = Sieg
defeat = Niederlage
draw = Unentschieden
end-eliminated = Alle anderen Stämme sind ausgelöscht.
end-armageddon = Armageddon hat die Partie entschieden.
end-scripted = Das Level ist zu Ende.
tribe-won = Stamm { $tribe } hat gewonnen
end-hint = { $headline } - weiter mit der Leertaste
end-continue = Weiter mit der Leertaste oder einem Klick
time-played = Spielzeit { $time }
status-tribe = Stamm
status-people = Leute
status-buildings = Gebäude
status-mana = Mana
status-kills = Getötet
status-fights = Kämpfe gewonnen
status-burnt = Niedergebrannt
status = Stand
any-key-back = Zurück mit einer beliebigen Taste
speed = Tempo x{ $n }
flyby = Kameraflug
flyby-cancelled = Kameraflug abgebrochen

## Loading

loading = Lade
loading-models = Modelle
loading-sprites = Bilder der Einheiten
loading-map = Karte wird vorbereitet

## Shortcuts

do-forward = Nach vorn schieben
do-back = Nach hinten schieben
do-strafe-left = Nach links schieben
do-strafe-right = Nach rechts schieben
do-rotate-left = Nach links drehen
do-rotate-right = Nach rechts drehen
do-tilt-up = Nach oben neigen
do-tilt-down = Nach unten neigen
do-zoom-in = Heranzoomen
do-zoom-out = Herauszoomen
do-fov-wider = Weiteres Sichtfeld
do-fov-narrower = Engeres Sichtfeld
do-aerial = Planetenansicht
do-aerial-now = Planetenansicht sofort
do-look-at-shaman = Zur Schamanin blicken
do-look-at-site = Zum Ort der Wiedergeburt blicken
do-turn-plan = Bauplan drehen
do-stop = Auswahl anhalten
do-cast-self = Gewählten Zauber wirken
do-next-level = Nächstes Level
do-quick-save = Schnell speichern
do-quick-load = Schnell laden
do-encyclopaedia = Enzyklopädie
do-follow = Dem zuletzt befehligten Anhänger folgen
do-follow-angel = Deinem Todesengel folgen
do-status = Übersicht
do-previous-level = Voriges Level
do-grid = Feldraster
do-debug-overlay = Debug-Anzeige
do-editor = Welteditor
do-view-presets = Ansichtsvorgaben
do-camera-readout = Kamerawerte
do-pause = Spiel anhalten
do-faster = Spiel schneller
do-slower = Spiel langsamer
do-release-patrol = Patrouille der Anhänger auflösen
do-cancel-flyby = Laufenden Kameraflug abbrechen
do-guard = Schamanin bewachen / nicht mehr bewachen
do-call-to-arms = Zu den Waffen: Leute nahe dem Turm eines Kriegers greifen an
mouse-groups = Gruppen: wählen, ansehen
mouse-groups-how = 1-6, Alt+1-6 (Umschalt+1-6: Auswahl merken)
mouse-before = Die vorige Auswahl
mouse-before-how = Umschalt+Rücktaste
mouse-numbers = Nummern der Gruppen zeigen
mouse-numbers-how = , (gehalten)
mouse-select = Einheit auswählen
mouse-select-how = Linksklick (Strg: hinzufügen)
mouse-box = Im Rahmen auswählen
mouse-box-how = Links ziehen
mouse-order = Der Auswahl befehlen
mouse-order-how = Linksklick: Boden, Baum, Gebäude, Fahrzeug, Feind
mouse-deselect = Auswahl aufheben
mouse-deselect-how = Rechtsklick
mouse-put-out = Lagerfeuer löschen, Bauplan verwerfen
mouse-put-out-how = Umschalt + Rechtsklick
mouse-scroll = Schieben
mouse-scroll-how = Maus an den Fensterrand
mouse-rotate = Drehen und neigen
mouse-rotate-how = Mit der mittleren Taste ziehen
mouse-zoom = Zoomen (Strg: neigen, Umschalt: Sichtfeld)
mouse-zoom-how = Mausrad
mouse-shaman = Nur die Schamanin auswählen
mouse-shaman-how = Linksklick auf ihr Bild
mouse-look = Zur Schamanin blicken
mouse-look-how = Rechtsklick auf ihr Bild
mouse-pause = Pausenmenü
mouse-fullscreen = Vollbild
mouse-fullscreen-how = F11
mouse-points = Kamerapunkte
mouse-points-how = Z, X, C, V (Umschalt: merken)
mouse-tabs = Reiter der Leiste, Schalter Beschlagnahmen
mouse-tabs-how = Einfg Gebäude, Pos1 Zauber, Bild auf Anhänger, L
mouse-editor = Pinsel des Editors
mouse-editor-how = R heben, F senken (Umschalt: angleichen), T ebnen, Y glätten, M markieren, B Brücke, [ ] Radius, O Baum pflanzen (Klick), Strg+S speichern
key-up = Auf
key-down = Ab
key-left = Links
key-right = Rechts
key-page-up = Bild auf
key-page-down = Bild ab
key-numpad-enter = Num Eingabe
key-numpad = Num
key-ctrl = Strg+
key-home = Pos1
key-end = Ende
key-shift = Umschalt+
key-space = Leertaste

## The panel

use-building = Rechtsklick: zum nächsten blicken. Umschalt+Klick mit ausgewählten Leuten: sie hineinschicken.
camp-fire = Lagerfeuer
camp-fire-about = Sofort entzündet, ohne Holz, auf flachem freiem Boden; ohne Wachen geht es aus.
build-hut = Hütte
build-drum-tower = Trommelturm
build-temple = Tempel
build-spy-hut = Spionhütte
build-warrior-hut = Kriegerhütte
build-firewarrior-hut = Feuerkriegerhütte
build-boat-hut = Bootshütte
build-airship-hut = Ballonhütte
build-other = Gebäude
place-building = Klick zum Setzen: die Leertaste dreht es, Rechtsklick auf die Karte legt es weg.
spell-free = frei
spell-unknown =
    Unbekannter Zauber
    Entdecke ihn (bete ein Totem an), um ihn zu wirken.
spell-provided =
    { $name }
    { $shots ->
        [one] Geschenkt: noch { $shots } Mal, lädt nicht nach.
       *[other] Geschenkt: noch { $shots } Mal, lädt nicht nach.
    }
spell-unlimited = Unbegrenzt oft.
spell-paused = angehalten bei { $percent }% (Rechtsklick: weiterladen)
spell-recharging = lädt, { $percent }% (Rechtsklick: anhalten)
spell-full = voll
spell-charges =
    { $name }
    { $charges }/{ $max } Ladungen, { $state }. Kostet { $cost } Mana.

## Spells, as short as a tile takes

short-blast = Stoß
short-convert = Bekehren
short-swarm = Schwarm
short-invisibility = Unsicht.
short-hypnotism = Hypnose
short-whirlwind = Wirbel
short-land-bridge = Brücke
short-lightning = Blitz
short-flatten = Ebnen
short-erosion = Erosion
short-swamp = Sumpf
short-earthquake = Beben
short-firestorm = Feuer
short-angel-of-death = Engel
short-volcano = Vulkan
short-armageddon = Armageddon
short-ghost-army = Geister
short-magical-shield = Schild
short-teleport = Teleport
short-bloodlust = Blutrausch

## Tabs, the shaman, the counts

panel-spells = Zauber
panel-build = Bauen
panel-stats = Volk
no-shaman = Keine Schamanin
reincarnating = Wiedergeburt in { $secs }s
hp = LP
mana = Mana
people = Leute
row-selected = Gewählt
row-idle = Müßig
row-housed = Im Haus
row-working = Arbeit
row-in-boat = Im Boot
row-in-balloon = Im Ballon
cell-selected = { $what } ausgewählt.
units = Einheiten
cell-people =
    { $row }: { $n } { $what }, davon { $picked } ausgewählt.
    Klick: der nächste dazu. Strg + Klick: 5. Umschalt + Klick: alle.
braves = Tapfere
warriors = Krieger
firewarriors = Feuerkrieger
preachers = Prediger
spies = Spione
shamans = Schamaninnen
wildmen = Wilde
angels-of-death = Todesengel
hut-small = Klein
hut-medium = Mittel
hut-large = Groß
huts = Hütten
all = Alle

## A plan that cannot stand there

refused-many = Zu viele Gebäude
refused-close = Zu nah an einem Gebäude
refused-far = Zu weit von deinen Gebäuden
refused-shore = Braucht ein Ufer
refused-water = Zu nah am Wasser
refused-steep = Zu steil
refused-obstacle = Etwas ist im Weg
refused-site = An einem Ort der Wiedergeburt
refused-ashes = Auf verwüstetem Boden
refused-fog = Noch nicht erkundet

## Tooltips

rebuild = Wieder aufbauen
dismantle = Abreißen
unload = Aussteigen lassen
reward-fog = Unbekanntes Land aufgedeckt
reward-cast = Die Wirkung eines Zaubers
reward-teleport = Die Schamanin versetzt
reward-island = Eine versunkene Insel gehoben
reward-totem = Ein Totem erhebt sich
reward-person = Eine Person
reward-vehicle = Ein Fahrzeug
reward-angels = Todesengel
reward-spells = Alle Zauber aufgeladen
reward-fire = Feuer
reward-explosion = Eine Explosion
reward-smoke = Rauch
reward-unknown = Etwas Unbekanntes
no-wood = Kein Holz in der Nähe
tree = Baum
wood = Holz
ashes = Verbrannter Boden
ashes-about = Hier lässt sich noch nichts bauen
reward-built-once = { $what } (einmal gebaut)
reward-one-cast = { $what } (einmal gewirkt)
reward-mana = { $n } Mana
teaches = Lehrt: { $what }
swamp-dead = Sumpf: { $n }/{ $cap } Tote

## Messages

message-n = Nachricht { $n }
message-story = Geschichte
message-objective = Ziel
message-information = Hinweis
message-return = Zurück
tip-mana-lost = Mana geht verloren: Alle Zauber, die noch laden könnten, sind angehalten. Ein Rechtsklick auf einen angehaltenen Zauber lässt ihn weiterladen.
tip-slow-charge = Deine Zauber laden langsam. Mehr Anhänger, vor allem beschäftigte, bringen mehr Mana.
alert-spell =
    Zauber gewirkt
    Klick: hinsehen, noch einmal: zurück. Umschalt + Rechtsklick: löschen.
alert-battle =
    Kampf
    Klick: hinsehen, noch einmal: zurück. Umschalt + Rechtsklick: löschen.
alert-worship =
    Anbetung
    Klick: hinsehen, noch einmal: zurück. Umschalt + Rechtsklick: löschen.
ok = OK
delete = Löschen
exit = Verlassen
message = Nachricht

## The credits

by-contributors = von seinen Mitwirkenden

## The engine's own names of things (`texts::t_name`)

name-shaman = Schamanin
name-brave = Tapferer
name-warrior = Krieger
name-preacher = Prediger
name-spy = Spion
name-firewarrior = Feuerkrieger
name-wildman = Wilder
name-angel-of-death = Todesengel
name-blast = Feuerstoß
name-convert = Bekehren
name-swarm = Schwarm
name-invisibility = Unsichtbarkeit
name-hypnotism = Hypnose
name-whirlwind = Wirbelsturm
name-land-bridge = Landbrücke
name-lightning = Blitz
name-flatten = Einebnen
name-erosion = Erosion
name-swamp = Sumpf
name-earthquake = Erdbeben
name-firestorm = Feuersturm
name-volcano = Vulkan
name-armageddon = Armageddon
name-ghost-army = Geisterarmee
name-magical-shield = Zauberschild
name-teleportation = Teleportation
name-bloodlust = Blutrausch
name-hut = Hütte
name-drum-tower = Trommelturm
name-temple = Tempel
name-spy-hut = Spionhütte
name-warrior-hut = Kriegerhütte
name-firewarrior-hut = Feuerkriegerhütte
name-reconversion = Rückbekehrung
name-wall = Mauer
name-gate = Tor
name-boat-hut = Bootshütte
name-airship-hut = Ballonhütte
name-guard-post = Wachposten
name-vault-of-knowledge = Pyramide des Wissens
name-prison = Gefängnis
name-building = Gebäude
name-boat = Boot
name-balloon = Ballon
name-totem = Totem
name-winged-death-totem = Totem des geflügelten Todes
name-prayer-totem = Gebetstotem
name-stone-head = Steinkopf
name-totem-pole = Totempfahl
name-blue = Blau
name-red = Rot
name-yellow = Gelb
name-green = Grün

## What someone is doing (`texts::t_name`)

name-idle = Müßig
name-walking = Geht
name-stranded = Sitzt fest
name-worshipping = Betet
name-casting = Zaubert
name-landing = Landet
name-drowning = Ertrinkt
name-tumbling = Stürzt
name-settling = Fängt sich
name-imprisoned = Gefangen
name-freed = Befreit
name-panicking = In Panik
name-burning = Brennt
name-dying = Stirbt
name-dead = Tot
name-raising-stones = Setzt Steine
name-around-the-fire = Am Feuer
name-eating = Isst
name-drinking = Trinkt
name-cutting-wood = Fällt Holz
name-picking-up-wood = Hebt Holz
name-holding-wood = Trägt Holz
name-flattening = Ebnet Boden
name-entering = Geht hinein
name-boarding = Steigt ein
name-getting-off = Steigt aus
name-hammering = Hämmert
name-attacking = Greift an
name-guarding = Hält Wache
name-fighting = Kämpft
name-listening = Hört zu
name-queuing = Wartet
name-preaching = Predigt
name-setting-fire = Legt Feuer
name-hunting = Jagt
name-carrying = Trägt Beute
name-captured = Gepackt
name-whirled = Im Wirbel
name-gathered = Versammelt
forward = Vor
home = Anfang
close = Schließen
