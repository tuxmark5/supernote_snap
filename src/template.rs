/**************************************************************************************************/

/// What a page has printed on it, as far as lines snap to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Template {
    /// The 5 mm grid of the note app. Stands for all others too.
    #[default]
    Square,

    /// Those of `templates/`.
    Isometric,
}

impl Template {
    /// In the order of their numbers.
    pub const ALL: [Self; 2] = [Self::Square, Self::Isometric];

    /// Takes the name that the note app has for it, with some prefix of its own.
    pub fn from_name(name: &str) -> Self {
        if name.contains("isometric_5mm") {
            Self::Isometric
        } else {
            Self::Square
        }
    }

    /// The distance between two points where its lines cross, along any of them; in pixels.
    pub fn pitch(self) -> f64 {
        match self {
            Self::Square => 59.0,
            Self::Isometric => 60.0,
        }
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names() {
        assert_eq!(
            Template::from_name("user_h_isometric_5mm_black"),
            Template::Isometric
        );
        assert_eq!(Template::from_name("style_h_5mm_grid"), Template::Square);
        assert_eq!(Template::from_name(""), Template::Square);
    }

    #[test]
    fn is_in_the_order_of_numbers() {
        assert!(Template::ALL.iter().enumerate().all(|(i, &template)| template as usize == i));
    }
}

/**************************************************************************************************/
