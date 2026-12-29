//! Serde for the fixed-size arrays serde's derive does not cover: `Option<[T; N]>` over 32 elements.

pub mod option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Serialize, const N: usize>(
        v: &Option<[T; N]>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|a| a.as_slice()).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
        d: D,
    ) -> Result<Option<[T; N]>, D::Error> {
        let v: Option<Vec<T>> = Option::deserialize(d)?;
        v.map(|v| {
            let len = v.len();
            v.try_into()
                .map_err(|_| serde::de::Error::invalid_length(len, &"an array of the saved length"))
        })
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Holder(#[serde(with = "super::option")] Option<[(u8, u8); 40]>);

    fn reread(v: &impl serde::Serialize) -> Result<Holder, ciborium::value::Error> {
        ciborium::Value::serialized(v)?.deserialized()
    }

    #[test]
    fn an_optional_big_array_round_trips() {
        for h in [Holder(None), Holder(Some([(1, 2); 40]))] {
            assert_eq!(reread(&h).unwrap(), h);
        }
    }

    #[test]
    fn a_wrong_length_is_an_error() {
        assert!(reread(&Some(vec![(0u8, 0u8); 3])).is_err());
    }
}
