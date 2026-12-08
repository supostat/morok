use morok_style::{OpacityValue, Theme};

/// The opacity an `opacity` declaration gives, its token resolved against the theme: from
/// `0.0`, invisible, to `1.0`, opaque.
pub(crate) fn resolved_opacity(opacity: OpacityValue, theme: &Theme) -> f32 {
    let amount = match opacity {
        OpacityValue::Number(amount) => amount,
        OpacityValue::Token(token) => theme.resolve(token).0,
    };
    amount.clamp(0.0, 1.0)
}
