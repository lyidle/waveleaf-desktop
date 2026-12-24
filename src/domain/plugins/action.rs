use super::*;
use crate::domain::lyrics::Colors;

impl Plugin {
    pub fn colors(&self) -> [Colors; 2] {
        let mut fields = self.content.split(',');
        let mut read = || {
            u32::from_str_radix(fields.next().expect("validated field"), 16)
                .expect("validated color")
        };
        std::array::from_fn(|_| Colors {
            current: read(),
            next: read(),
            stroke: read(),
            shadow: read(),
        })
    }
}
