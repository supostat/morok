use morok_style::{
    AnimatableProperties, AnimatableProperty, BackgroundImage, BoxShadow, Color, ColorValue, Declaration,
    FontWeightValue, LetterSpacing, LineHeight, StyleRule, StyleSheet, Theme, Tracking,
};

use crate::motion::transform_step::resolve_into;
use crate::style::computed_style::ComputedStyle;
use crate::style::declaration_source::DeclarationSource;
use crate::style::effect_style::EffectStyle;
use crate::style::inline_style::InlineStyle;
use crate::style::layout_style::LayoutStyle;
use crate::style::motion_style::MotionStyle;
use crate::style::paint_style::{INITIAL_COLOR, PaintStyle, TRANSPARENT};
use crate::style::positioning::Positioning;
use crate::style::resolved_length::ResolvedLength;
use crate::style::resolved_length_or_auto::ResolvedLengthOrAuto;
use crate::style::resolved_opacity::resolved_opacity;
use crate::style::selector_target::SelectorTarget;
use crate::style::style_lists::StyleLists;
use crate::style::styled_parent::StyledParent;
use crate::style::text_style::TextStyle;

/// Computes the style of an element from the rules that match it, its inline declarations, its
/// parent and the active theme.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StyleResolver<'a> {
    pub(crate) style_sheet: &'a StyleSheet,
    pub(crate) theme: &'a Theme,
}

impl<'a> StyleResolver<'a> {
    /// `matched_rules` is scratch space; it comes back holding the rules that matched, in cascade
    /// order. The lists of the style are resolved into `lists`.
    pub(crate) fn resolve(
        self,
        subject: SelectorTarget<'_>,
        parent: Option<StyledParent<'_>>,
        inline_style: &InlineStyle,
        matched_rules: &mut Vec<u32>,
        lists: &mut StyleLists,
    ) -> ComputedStyle {
        self.collect_matched_rules(subject, parent.map(|parent| parent.target), matched_rules);
        let inherited_color = parent.map_or(INITIAL_COLOR, |parent| parent.color);
        let color = self.cascaded_color(matched_rules, inline_style, inherited_color);
        let mut style = ComputedStyle {
            layout: LayoutStyle::INITIAL,
            paint: PaintStyle::initial(color),
            text: parent.map_or(TextStyle::INITIAL, |parent| parent.text.inherited()),
            effects: EffectStyle::INITIAL,
            motion: MotionStyle::INITIAL,
        };
        lists.transform.clear();
        lists.box_shadow.clear();
        for &rule in matched_rules.iter() {
            for (position, declaration) in self.rule(rule).declarations.iter().enumerate() {
                let source = DeclarationSource::Rule {
                    rule,
                    declaration: position as u32,
                };
                self.apply(&mut style, lists, declaration, source);
            }
        }
        for (position, declaration) in inline_style.declarations().iter().enumerate() {
            let source = DeclarationSource::Inline {
                declaration: position as u32,
                revision: inline_style.revision(),
            };
            self.apply(&mut style, lists, declaration, source);
        }
        if let Some(spacing) = self.cascaded_letter_spacing(matched_rules, inline_style) {
            style.text.letter_spacing = self.letter_spacing(spacing, style.text.font_size);
        }
        style
    }

    /// Whether a child rule matches `child` under one of the two parents and not under the other,
    /// so that changing the parent from one to the other changes the style of the child.
    pub(crate) fn child_rules_tell_parents_apart(
        self,
        child: SelectorTarget<'_>,
        parent_before: SelectorTarget<'_>,
        parent_after: SelectorTarget<'_>,
    ) -> bool {
        self.keyed_rules(child)
            .filter(|rule| child.matches(&rule.selector.subject))
            .filter_map(|rule| rule.selector.parent.as_ref())
            .any(|parent_selector| parent_before.matches(parent_selector) != parent_after.matches(parent_selector))
    }

    fn rule(self, rule: u32) -> &'a StyleRule {
        &self.style_sheet.rules[rule as usize]
    }

    /// The rules a class of the element keys, each paired with its position in the cascade.
    fn keyed_rule_positions(self, subject: SelectorTarget<'_>) -> impl Iterator<Item = u32> {
        subject
            .classes
            .iter()
            .flat_map(move |class| self.style_sheet.class_style(*class).rules.iter().copied())
    }

    fn keyed_rules(self, subject: SelectorTarget<'_>) -> impl Iterator<Item = &'a StyleRule> {
        self.keyed_rule_positions(subject).map(move |rule| self.rule(rule))
    }

    fn collect_matched_rules(
        self,
        subject: SelectorTarget<'_>,
        parent: Option<SelectorTarget<'_>>,
        matched_rules: &mut Vec<u32>,
    ) {
        matched_rules.clear();
        matched_rules.extend(self.keyed_rule_positions(subject).filter(|&rule| {
            let selector = &self.rule(rule).selector;
            let parent_matches = match &selector.parent {
                None => true,
                Some(parent_selector) => parent.is_some_and(|parent| parent.matches(parent_selector)),
            };
            parent_matches && subject.matches(&selector.subject)
        }));
        matched_rules.sort_unstable();
    }

    /// The `color` of the element. It is cascaded before every other property because they may
    /// refer to it as `currentColor`.
    fn cascaded_color(self, matched_rules: &[u32], inline_style: &InlineStyle, inherited_color: Color) -> Color {
        let rule_declarations = matched_rules
            .iter()
            .flat_map(|&rule| self.rule(rule).declarations.iter());
        rule_declarations
            .chain(inline_style.declarations())
            .filter_map(|declaration| match declaration {
                Declaration::Color(color) => Some(*color),
                _ => None,
            })
            .next_back()
            .map_or(inherited_color, |color| self.color(color, inherited_color))
    }

    /// The `letter-spacing` of the element. It is resolved after every other property because a
    /// spacing in em multiplies the font size the element ends up with, whichever of the two is
    /// declared first.
    fn cascaded_letter_spacing<'s>(
        self,
        matched_rules: &[u32],
        inline_style: &'s InlineStyle,
    ) -> Option<&'s LetterSpacing>
    where
        'a: 's,
    {
        let rule_declarations = matched_rules
            .iter()
            .flat_map(|&rule| self.rule(rule).declarations.iter());
        rule_declarations
            .chain(inline_style.declarations())
            .filter_map(|declaration| match declaration {
                Declaration::LetterSpacing(spacing) => Some(spacing),
                _ => None,
            })
            .next_back()
    }

    fn letter_spacing(self, spacing: &LetterSpacing, font_size: f32) -> f32 {
        match spacing {
            LetterSpacing::Length(length) => ResolvedLength::pixels_of(length, self.theme),
            LetterSpacing::Em(multiplier) => multiplier * font_size,
            LetterSpacing::Token(token) => match *self.theme.resolve(*token) {
                Tracking::Pixels(pixels) => pixels.0,
                Tracking::Em(multiplier) => multiplier * font_size,
            },
        }
    }

    fn color(self, color: ColorValue, current_color: Color) -> Color {
        match color {
            ColorValue::Token(token) => *self.theme.resolve(token),
            ColorValue::Transparent => TRANSPARENT,
            ColorValue::CurrentColor => current_color,
        }
    }

    fn apply(
        self,
        style: &mut ComputedStyle,
        lists: &mut StyleLists,
        declaration: &Declaration,
        source: DeclarationSource,
    ) {
        let theme = self.theme;
        let current_color = style.paint.color;
        let ComputedStyle {
            layout,
            paint,
            text,
            effects,
            motion,
        } = style;
        match declaration {
            Declaration::Display(display) => layout.display = *display,
            Declaration::Position(position) => layout.positioning = Positioning::from(*position),
            Declaration::OverflowX(overflow) => layout.overflow_x = *overflow,
            Declaration::OverflowY(overflow) => layout.overflow_y = *overflow,
            Declaration::Width(size) => layout.width = ResolvedLengthOrAuto::of(size, theme),
            Declaration::Height(size) => layout.height = ResolvedLengthOrAuto::of(size, theme),
            Declaration::MinWidth(size) => layout.min_width = ResolvedLengthOrAuto::of(size, theme),
            Declaration::MinHeight(size) => layout.min_height = ResolvedLengthOrAuto::of(size, theme),
            Declaration::MaxWidth(size) => layout.max_width = ResolvedLengthOrAuto::of(size, theme),
            Declaration::MaxHeight(size) => layout.max_height = ResolvedLengthOrAuto::of(size, theme),
            Declaration::Margin(side, margin) => layout.margin[*side] = ResolvedLengthOrAuto::of(margin, theme),
            Declaration::Padding(side, padding) => layout.padding[*side] = ResolvedLength::of(padding, theme),
            Declaration::Inset(side, inset) => layout.inset[*side] = ResolvedLengthOrAuto::of(inset, theme),
            Declaration::FlexDirection(direction) => layout.flex_direction = *direction,
            Declaration::FlexWrap(wrap) => layout.flex_wrap = *wrap,
            Declaration::FlexGrow(grow) => layout.flex_grow = *grow,
            Declaration::FlexShrink(shrink) => layout.flex_shrink = *shrink,
            Declaration::FlexBasis(basis) => layout.flex_basis = ResolvedLengthOrAuto::of(basis, theme),
            Declaration::JustifyContent(alignment) => layout.justify_content = *alignment,
            Declaration::AlignContent(alignment) => layout.align_content = *alignment,
            Declaration::JustifyItems(alignment) => layout.justify_items = *alignment,
            Declaration::AlignItems(alignment) => layout.align_items = *alignment,
            Declaration::JustifySelf(alignment) => layout.justify_self = *alignment,
            Declaration::AlignSelf(alignment) => layout.align_self = *alignment,
            Declaration::RowGap(gap) => layout.row_gap = ResolvedLength::of(gap, theme),
            Declaration::ColumnGap(gap) => layout.column_gap = ResolvedLength::of(gap, theme),
            Declaration::GridTemplateColumns(_) => layout.grid_template_columns = Some(source),
            Declaration::GridTemplateRows(_) => layout.grid_template_rows = Some(source),
            Declaration::GridAutoColumns(_) => layout.grid_auto_columns = Some(source),
            Declaration::GridAutoRows(_) => layout.grid_auto_rows = Some(source),
            Declaration::GridAutoFlow(flow) => layout.grid_auto_flow = *flow,
            Declaration::GridColumnStart(line) => layout.grid_column_start = *line,
            Declaration::GridColumnEnd(line) => layout.grid_column_end = *line,
            Declaration::GridRowStart(line) => layout.grid_row_start = *line,
            Declaration::GridRowEnd(line) => layout.grid_row_end = *line,
            Declaration::BorderWidth(side, width) => {
                layout.border_width[*side] = ResolvedLength::pixels_of(width, theme);
            }
            Declaration::BorderStyle(side, line_style) => layout.border_style[*side] = *line_style,
            Declaration::BackgroundColor(_)
            | Declaration::BackgroundImage(_)
            | Declaration::BorderColor(..)
            | Declaration::BorderRadius(..)
            | Declaration::BoxShadow(_)
            | Declaration::OutlineWidth(_)
            | Declaration::OutlineStyle(_)
            | Declaration::OutlineColor(_)
            | Declaration::OutlineOffset(_)
            | Declaration::ObjectFit(_)
            | Declaration::PlaceholderColor(_)
            | Declaration::SelectionBackgroundColor(_) => {
                self.apply_paint(paint, lists, declaration, source, current_color);
            }
            Declaration::CaretColor(color) => {
                text.caret_color = match color {
                    ColorValue::CurrentColor => None,
                    ColorValue::Token(_) | ColorValue::Transparent => Some(self.color(*color, current_color)),
                };
            }
            Declaration::Color(_) | Declaration::LetterSpacing(_) => {}
            Declaration::FontFamily(_)
            | Declaration::FontSize(_)
            | Declaration::FontWeight(_)
            | Declaration::FontStyle(_)
            | Declaration::LineHeight(_)
            | Declaration::TextAlign(_)
            | Declaration::TextDecoration(_)
            | Declaration::TextOverflow(_)
            | Declaration::WhiteSpace(_)
            | Declaration::OverflowWrap(_)
            | Declaration::FontVariantNumeric(_)
            | Declaration::UserSelect(_) => self.apply_text(text, declaration),
            Declaration::Opacity(_)
            | Declaration::Transform(_)
            | Declaration::TransformOrigin(..)
            | Declaration::Filter(_)
            | Declaration::BackdropFilter(_)
            | Declaration::MixBlendMode(_) => self.apply_effect(effects, lists, declaration, source),
            Declaration::TransitionProperty(_)
            | Declaration::TransitionDuration(_)
            | Declaration::TransitionTimingFunction(_)
            | Declaration::TransitionDelay(_)
            | Declaration::AnimationName(_)
            | Declaration::AnimationDuration(_)
            | Declaration::AnimationTimingFunction(_)
            | Declaration::AnimationDelay(_)
            | Declaration::AnimationIterationCount(_)
            | Declaration::AnimationDirection(_)
            | Declaration::AnimationFillMode(_) => apply_motion(motion, declaration, source),
        }
    }

    /// The properties that only painting reads; `currentColor` is `current_color`.
    fn apply_paint(
        self,
        paint: &mut PaintStyle,
        lists: &mut StyleLists,
        declaration: &Declaration,
        source: DeclarationSource,
        current_color: Color,
    ) {
        let theme = self.theme;
        match declaration {
            Declaration::BackgroundColor(color) => {
                paint.background_color = self.color(*color, current_color);
                follow_color(paint, AnimatableProperty::BackgroundColor, *color);
            }
            Declaration::BackgroundImage(image) => {
                paint.background_image = match image {
                    BackgroundImage::None => None,
                    BackgroundImage::Gradient(_) => Some(source),
                };
            }
            Declaration::BorderColor(side, color) => {
                paint.border_color[*side] = self.color(*color, current_color);
                follow_color(paint, AnimatableProperty::BorderColor(*side), *color);
            }
            Declaration::BorderRadius(corner, radius) => {
                paint.border_radius[*corner] = ResolvedLength::pixels_of(radius, theme);
            }
            Declaration::BoxShadow(shadow) => {
                lists.box_shadow.clear();
                if let BoxShadow::Token(token) = shadow {
                    lists.box_shadow.extend_from_slice(&theme.resolve(*token).layers);
                }
            }
            Declaration::OutlineWidth(width) => paint.outline_width = ResolvedLength::pixels_of(width, theme),
            Declaration::OutlineStyle(line_style) => paint.outline_style = *line_style,
            Declaration::OutlineColor(color) => {
                paint.outline_color = self.color(*color, current_color);
                follow_color(paint, AnimatableProperty::OutlineColor, *color);
            }
            Declaration::OutlineOffset(offset) => paint.outline_offset = ResolvedLength::pixels_of(offset, theme),
            Declaration::ObjectFit(fit) => paint.object_fit = *fit,
            Declaration::PlaceholderColor(color) => paint.placeholder_color = Some(self.color(*color, current_color)),
            Declaration::SelectionBackgroundColor(color) => {
                paint.selection_background = Some(self.color(*color, current_color));
            }
            _ => unreachable!("only the paint properties are applied here"),
        }
    }

    /// The properties that set text.
    fn apply_text(self, text: &mut TextStyle, declaration: &Declaration) {
        let theme = self.theme;
        match declaration {
            Declaration::FontFamily(families) => text.font_family = Some(*families),
            Declaration::FontSize(size) => text.font_size = ResolvedLength::pixels_of(size, theme).max(0.0),
            Declaration::FontWeight(weight) => {
                text.font_weight = match weight {
                    FontWeightValue::Token(token) => *theme.resolve(*token),
                    FontWeightValue::Keyword(weight) => *weight,
                };
            }
            Declaration::FontStyle(font_style) => text.font_style = *font_style,
            Declaration::LineHeight(line_height) => {
                text.line_height = match line_height {
                    LineHeight::Normal => None,
                    LineHeight::Token(token) => Some(theme.resolve(*token).0),
                };
            }
            Declaration::TextAlign(alignment) => text.text_align = *alignment,
            Declaration::TextDecoration(decoration) => text.text_decoration = *decoration,
            Declaration::TextOverflow(overflow) => text.text_overflow = *overflow,
            Declaration::WhiteSpace(white_space) => text.white_space = *white_space,
            Declaration::OverflowWrap(wrap) => text.overflow_wrap = *wrap,
            Declaration::FontVariantNumeric(numeric) => text.font_variant_numeric = *numeric,
            Declaration::UserSelect(user_select) => text.user_select = *user_select,
            _ => unreachable!("only the text properties are applied here"),
        }
    }

    /// The properties that composite the element and its content as a group. A list stays
    /// where it is declared and is read from there; an empty one is no list at all.
    fn apply_effect(
        self,
        effects: &mut EffectStyle,
        lists: &mut StyleLists,
        declaration: &Declaration,
        source: DeclarationSource,
    ) {
        let theme = self.theme;
        match declaration {
            Declaration::Opacity(opacity) => effects.opacity = resolved_opacity(*opacity, theme),
            Declaration::Transform(functions) => {
                resolve_into(functions, theme, &mut lists.transform);
                effects.has_transform = !functions.is_empty();
            }
            Declaration::TransformOrigin(horizontal, vertical) => {
                effects.transform_origin_x = ResolvedLength::of(horizontal, theme);
                effects.transform_origin_y = ResolvedLength::of(vertical, theme);
            }
            Declaration::Filter(functions) => effects.filter = (!functions.is_empty()).then_some(source),
            Declaration::BackdropFilter(functions) => {
                effects.backdrop_filter = (!functions.is_empty()).then_some(source);
            }
            Declaration::MixBlendMode(mode) => effects.mix_blend_mode = *mode,
            _ => unreachable!("only the effect properties are applied here"),
        }
    }
}

/// The longhands of `transition` and `animation`. Their lists stay where they are declared and
/// are read from there.
fn apply_motion(motion: &mut MotionStyle, declaration: &Declaration, source: DeclarationSource) {
    let slot = match declaration {
        Declaration::TransitionProperty(_) => &mut motion.transition_property,
        Declaration::TransitionDuration(_) => &mut motion.transition_duration,
        Declaration::TransitionTimingFunction(_) => &mut motion.transition_timing_function,
        Declaration::TransitionDelay(_) => &mut motion.transition_delay,
        Declaration::AnimationName(_) => &mut motion.animation_name,
        Declaration::AnimationDuration(_) => &mut motion.animation_duration,
        Declaration::AnimationTimingFunction(_) => &mut motion.animation_timing_function,
        Declaration::AnimationDelay(_) => &mut motion.animation_delay,
        Declaration::AnimationIterationCount(_) => &mut motion.animation_iteration_count,
        Declaration::AnimationDirection(_) => &mut motion.animation_direction,
        Declaration::AnimationFillMode(_) => &mut motion.animation_fill_mode,
        _ => unreachable!("only the motion longhands are applied here"),
    };
    *slot = Some(source);
}

/// Records whether a color property is `currentColor`, so that it follows `color` in motion.
fn follow_color(paint: &mut PaintStyle, property: AnimatableProperty, color: ColorValue) {
    let property = AnimatableProperties::of(property);
    paint.follows_color = if color == ColorValue::CurrentColor {
        paint.follows_color.union(property)
    } else {
        paint.follows_color.difference(property)
    };
}
