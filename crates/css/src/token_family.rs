#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TokenFamily {
    Color,
    Space,
    Radius,
    Size,
    Border,
    Opacity,
    Font,
    Text,
    Shadow,
    Motion,
}

impl TokenFamily {
    pub(crate) const PREFIXES: &str =
        "color-, space-, radius-, size-, border-, opacity-, font-, text-, shadow-, motion-";

    pub(crate) fn named(family: &str) -> Option<Self> {
        match family {
            "color" => Some(Self::Color),
            "space" => Some(Self::Space),
            "radius" => Some(Self::Radius),
            "size" => Some(Self::Size),
            "border" => Some(Self::Border),
            "opacity" => Some(Self::Opacity),
            "font" => Some(Self::Font),
            "text" => Some(Self::Text),
            "shadow" => Some(Self::Shadow),
            "motion" => Some(Self::Motion),
            _ => None,
        }
    }
}
