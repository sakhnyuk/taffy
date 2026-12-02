//! Sizes transferred through a box's preferred aspect ratio
use crate::geometry::Size;
use crate::style::CoreStyle;

/// A box's size after transferring it through the box's preferred aspect ratio
pub(crate) struct AspectRatioTransfer {
    /// The size, with an unset axis transferred from the other axis, unless that axis has an automatic minimum
    pub size: Size<Option<f32>>,
    /// The size transferred into an axis that has an automatic minimum. That axis is sized by its content (its
    /// min-content size in the inline axis), floored by this size.
    pub automatic_minimum: Size<Option<f32>>,
}

/// Transfers a size in one axis through `aspect_ratio` into the other axis, if that axis is unset.
///
/// The axis the size is transferred into (the ratio-dependent axis) has an automatic minimum of its min-content
/// size when its `min-*` is `auto` and the box is neither replaced nor a scroll container in that axis
/// (<https://drafts.csswg.org/css-sizing-4/#aspect-ratio-minimum>). Such an axis is left unset in `size`, and the
/// transferred size goes to `automatic_minimum`: content larger than the ratio's size grows the box.
pub(crate) fn transfer_aspect_ratio(
    style: &impl CoreStyle,
    size: Size<Option<f32>>,
    aspect_ratio: Option<f32>,
) -> AspectRatioTransfer {
    let transferred = size.maybe_apply_aspect_ratio(aspect_ratio);
    if transferred == size || style.is_replaced() {
        return AspectRatioTransfer { size: transferred, automatic_minimum: Size::NONE };
    }
    let min_size = style.min_size();
    let overflow = style.overflow();
    let has_automatic_minimum = Size {
        width: size.width.is_none() && min_size.width.is_auto() && !overflow.x.is_scroll_container(),
        height: size.height.is_none() && min_size.height.is_auto() && !overflow.y.is_scroll_container(),
    };
    AspectRatioTransfer {
        size: Size {
            width: transferred.width.filter(|_| !has_automatic_minimum.width),
            height: transferred.height.filter(|_| !has_automatic_minimum.height),
        },
        automatic_minimum: Size {
            width: transferred.width.filter(|_| has_automatic_minimum.width),
            height: transferred.height.filter(|_| has_automatic_minimum.height),
        },
    }
}
