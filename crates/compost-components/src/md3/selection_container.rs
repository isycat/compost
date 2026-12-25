//! Pointer selection and copy for static Material text.

use std::{ops::Range, sync::Arc, time::Duration};

use compost_ui::{
    Color, CursorEventContent, Dp, FocusRequester, FocusState, KeyboardInput,
    KeyboardInputModifierNode, LayoutCoordinates, MOUSE_POINTER_ID, Modifier, PointerEventPass,
    PointerId, PointerInput, PointerInputModifierNode, PressKeyEventType, Px, PxPosition, PxSize,
    RenderSlot, State,
    clipboard::{ClipboardAction, ClipboardInput, ClipboardInputModifierNode},
    compost,
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
    pointer_input::PointerWait,
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    provide_context, remember,
    time::Instant,
    use_context,
    winit::keyboard::Key,
};
use parking_lot::Mutex;

use crate::{
    boxed::boxed,
    md3::{
        button::button,
        scrollable::ScrollableController,
        surface::surface,
        text::{CachedText, text},
        text_edit_core::{
            buffer_hit_offset, buffer_selection_endpoint, line_range_at_offset,
            word_range_at_offset,
        },
        theme::{MaterialTheme, TextSelectionColors},
    },
    pipelines::shape::command::ShapeCommand,
    row::row,
};

/// Allows users to select and copy text within the content while keeping its usual layout.
///
/// Pass the content's scroll controller to follow a selection dragged outside the viewport.
#[compost]
pub fn selection_container(
    content: RenderSlot,
    modifier: Option<Modifier>,
    scroll_controller: Option<State<ScrollableController>>,
) {
    let selection = remember(SelectionState::default);
    let focus = remember(FocusRequester::new).get();
    let colors = if let Some(colors) = use_context::<TextSelectionColors>() {
        colors.get()
    } else {
        use_context::<MaterialTheme>()
            .map(|theme| theme.with(|theme| TextSelectionColors::from_scheme(&theme.color_scheme)))
            .unwrap_or(TextSelectionColors {
                background: Color::new(0.26, 0.41, 0.85, 0.35),
                handle: Color::new(0.26, 0.41, 0.85, 1.0),
            })
    };
    let input = SelectionInput(selection);
    let modifier = modifier
        .unwrap_or_default()
        .focus_requester(focus)
        .focus_target()
        .on_focus_changed(move |focus: FocusState| {
            if !focus.is_focused()
                && selection
                    .with(|selection| selection.toolbar.is_none() && selection.range.is_some())
            {
                selection.with_mut(|selection| selection.range = None);
            }
        })
        .push_keyboard_input(input)
        .push_clipboard_input(input)
        .push_pointer_preview_input(input)
        .pointer_input(scroll_controller, move |scope| {
            select_with_pointer(scope, selection, focus, scroll_controller)
        });
    boxed().modifier(modifier).children(move || {
        provide_context(SelectionContext { selection, colors }, move || {
            content.render()
        });
        if let Some(anchor) = selection.with(SelectionState::toolbar_position) {
            let copied = selection.with(SelectionState::copy);
            popup(anchor)
                .preserve_focus_on_pointer_press(true)
                .on_dismiss_request(move || selection.with_mut(|state| state.toolbar = None))
                .child(move || {
                    let copied = copied.clone();
                    surface().elevation(Dp(4.0)).child(move || {
                        let copied = copied.clone();
                        row().children(move || {
                            if let Some(copied) = copied.clone() {
                                button()
                                    .text()
                                    .on_click(move || {
                                        compost_platform::clipboard::set_text(&copied);
                                        selection.with_mut(|state| {
                                            state.toolbar = None;
                                            state.range = None;
                                        });
                                    })
                                    .child(|| {
                                        text("Copy");
                                    });
                            }
                            button()
                                .text()
                                .on_click(move || {
                                    focus.request_focus();
                                    selection.with_mut(|state| {
                                        state.select_all();
                                        state.toolbar = None;
                                    });
                                })
                                .child(|| {
                                    text("Select all");
                                });
                        });
                    });
                });
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
struct SelectionToolbarPosition {
    x: f32,
    top: f32,
    bottom: f32,
}

impl PopupPositionPolicy for SelectionToolbarPosition {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let width = input.popup_size.width.to_f32();
        let height = input.popup_size.height.to_f32();
        let gap = Dp(8.0).to_px().to_f32();
        let x = self.x - width / 2.0;
        let above = self.top - height - gap;
        let y = if above >= input.bounds.y {
            above
        } else {
            self.bottom + gap
        };
        PxPosition::from_f32_xy(
            x.clamp(
                input.bounds.x,
                (input.bounds.x + input.bounds.width - width).max(input.bounds.x),
            ),
            y.clamp(
                input.bounds.y,
                (input.bounds.y + input.bounds.height - height).max(input.bounds.y),
            ),
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SelectionContext {
    selection: State<SelectionState>,
    pub(super) colors: TextSelectionColors,
}

pub(super) struct SpanLease {
    id: usize,
    selection: State<SelectionState>,
}

impl SpanLease {
    pub(super) fn new(context: SelectionContext) -> Self {
        let id = context.selection.with_mut(|selection| {
            let id = selection.next_id;
            selection.next_id += 1;
            id
        });
        Self {
            id,
            selection: context.selection,
        }
    }

    pub(super) fn span(&self) -> SelectionSpan {
        SelectionSpan {
            id: self.id,
            selection: self.selection,
        }
    }
}

impl Drop for SpanLease {
    fn drop(&mut self) {
        if self.selection.is_alive() {
            self.selection.with_mut(|selection| {
                selection.spans.retain(|span| span.id != self.id);
                if selection
                    .range
                    .as_ref()
                    .is_some_and(|range| range.start.span == self.id || range.end.span == self.id)
                {
                    selection.range = None;
                }
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SelectionSpan {
    id: usize,
    selection: State<SelectionState>,
}

impl SelectionSpan {
    pub(super) fn place(
        self,
        text: Arc<str>,
        shaped: Arc<Mutex<Option<CachedText>>>,
        coordinates: LayoutCoordinates,
    ) {
        let unchanged = self.selection.with(|selection| {
            selection.spans.iter().any(|span| {
                span.id == self.id && span.coordinates == coordinates && span.text == text
            })
        });
        if unchanged {
            return;
        }
        self.selection.with_mut(|selection| {
            selection.spans.retain(|span| span.id != self.id);
            selection.spans.push(Span {
                id: self.id,
                coordinates,
                text,
                shaped,
            });
            selection.spans.sort_by(|first, second| {
                let (a, b) = (
                    first.coordinates.window_bounds(),
                    second.coordinates.window_bounds(),
                );
                a.y.total_cmp(&b.y)
                    .then(a.x.total_cmp(&b.x))
                    .then(first.id.cmp(&second.id))
            });
        });
    }

    pub(super) fn draw_handles(
        self,
        fragment: &mut compost_ui::render::RenderFragment,
        color: Color,
    ) {
        let handles = self.selection.with(|state| {
            state
                .handles()
                .map(|handle| handle.filter(|handle| handle.span == self.id))
        });
        for handle in handles.into_iter().flatten() {
            handle.draw(fragment, color);
        }
    }

    pub(super) fn range(self) -> Option<Range<usize>> {
        self.selection.with(|selection| {
            selection.range.as_ref()?;
            selection
                .spans
                .iter()
                .position(|span| span.id == self.id)
                .and_then(|index| selection.selected_range(index))
        })
    }
}

struct Span {
    id: usize,
    coordinates: LayoutCoordinates,
    text: Arc<str>,
    shaped: Arc<Mutex<Option<CachedText>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Endpoint {
    span: usize,
    offset: usize,
}

struct Handle {
    span: usize,
    left: bool,
    coordinates: LayoutCoordinates,
    x: f32,
    line_top: f32,
    line_height: f32,
}

impl Handle {
    fn center(&self) -> PxPosition {
        let y = if self.left {
            self.line_top - Dp(6.0).to_px().to_f32()
        } else {
            self.line_top + self.line_height + Dp(6.0).to_px().to_f32()
        };
        PxPosition::from_f32_xy(self.x, y)
    }

    fn draw(&self, fragment: &mut compost_ui::render::RenderFragment, color: Color) {
        let center = self.center();
        let radius = Dp(6.0).to_px();
        let thickness = Dp(2.0).to_px();
        let x = self.x - thickness.to_f32() / 2.0;
        let y = if self.left { center.y } else { self.line_top };
        let line_height = Px::from_f32(self.line_height) + radius;
        let index = fragment.push_draw_command(ShapeCommand::Rect {
            color,
            corner_radii: [0.0; 4],
            corner_g2: [3.0; 4],
        });
        if let Some(op) = fragment.ops_mut().get_mut(index as usize) {
            op.position_override = Some(PxPosition::from_f32_xy(x, y));
            op.size_override = Some(PxSize::new(thickness, line_height));
        }
        let diameter = radius + radius;
        let index = fragment.push_draw_command(ShapeCommand::Ellipse { color });
        if let Some(op) = fragment.ops_mut().get_mut(index as usize) {
            op.position_override = Some(PxPosition::from_f32_xy(
                center.x - radius.to_f32(),
                center.y - radius.to_f32(),
            ));
            op.size_override = Some(PxSize::new(diameter, diameter));
        }
    }
}

#[derive(Default)]
struct SelectionState {
    next_id: usize,
    spans: Vec<Span>,
    range: Option<Range<Endpoint>>,
    touch_selection: bool,
    active_touch: Option<PointerId>,
    toolbar: Option<PxPosition>,
}

impl SelectionState {
    fn toolbar_position(&self) -> Option<SelectionToolbarPosition> {
        let pointer = self.toolbar?;
        let radius = Dp(6.0).to_px().to_f32();
        let mut top = pointer.y;
        let mut bottom = pointer.y;
        for handle in self.handles().into_iter().flatten() {
            let transform = handle.coordinates.local_to_window;
            let y = transform.map_point(handle.center()).y;
            let radius = radius * transform.scale();
            top = top.min(y - radius);
            bottom = bottom.max(y + radius);
        }
        Some(SelectionToolbarPosition {
            x: pointer.x,
            top,
            bottom,
        })
    }

    fn nearest_span(&self, point: PxPosition, allow_outside: bool) -> Option<&Span> {
        self.spans
            .iter()
            .filter(|span| {
                !span.text.is_empty()
                    && (allow_outside || span.coordinates.window_bounds().contains(point))
            })
            .min_by(|a, b| {
                let distance = |span: &Span| {
                    let bounds = span.coordinates.window_bounds();
                    let dx = point.x - point.x.clamp(bounds.x, bounds.x + bounds.width);
                    let dy = point.y - point.y.clamp(bounds.y, bounds.y + bounds.height);
                    dx * dx + dy * dy
                };
                distance(a).total_cmp(&distance(b))
            })
    }

    fn hit_range(
        &self,
        point: PxPosition,
        count: u8,
        allow_outside: bool,
    ) -> Option<Range<Endpoint>> {
        let span = self.nearest_span(point, allow_outside)?;
        let local = span.coordinates.local_to_window.inverse_point(point);
        let cached = span.shaped.lock();
        let data = &cached.as_ref()?.data;
        let buffer = data.selection_layout();
        let offset = buffer_hit_offset(buffer, local.x, local.y)?.min(span.text.len());
        let offset = span.text.floor_char_boundary(offset);
        let range = match count {
            2 => word_range_at_offset(&span.text, offset).unwrap_or(offset..offset),
            3 => line_range_at_offset(&span.text, offset),
            _ => offset..offset,
        };
        let endpoint = |offset| Endpoint {
            span: span.id,
            offset,
        };
        Some(endpoint(range.start)..endpoint(range.end))
    }

    fn position(&self, endpoint: Endpoint) -> Option<(usize, usize)> {
        self.spans
            .iter()
            .position(|span| span.id == endpoint.span)
            .map(|index| (index, endpoint.offset))
    }

    fn selected_range(&self, index: usize) -> Option<Range<usize>> {
        let range = self.range.as_ref()?;
        let (start, end) = (self.position(range.start)?, self.position(range.end)?);
        let ((start_index, start), (end_index, end)) = (start.min(end), start.max(end));
        if index < start_index || index > end_index {
            return None;
        }
        let text = &self.spans[index].text;
        let first = if index == start_index { start } else { 0 };
        let last = if index == end_index { end } else { text.len() };
        (first < last && text.is_char_boundary(first) && text.is_char_boundary(last))
            .then_some(first..last)
    }

    fn copy(&self) -> Option<String> {
        let mut selected = self
            .spans
            .iter()
            .enumerate()
            .filter_map(|(index, span)| Some(&span.text[self.selected_range(index)?]));
        let mut text = selected.next()?.to_owned();
        for line in selected {
            text.push('\n');
            text.push_str(line);
        }
        Some(text)
    }

    fn handles(&self) -> [Option<Handle>; 2] {
        let Some(range) = self
            .range
            .as_ref()
            .filter(|range| self.touch_selection && range.start != range.end)
        else {
            return [None, None];
        };
        let crossed = self.position(range.start) > self.position(range.end);
        [(range.start, true), (range.end, false)].map(|(endpoint, is_start)| {
            let span = self.spans.iter().find(|span| span.id == endpoint.span)?;
            let cached = span.shaped.lock();
            let buffer = cached.as_ref()?.data.selection_layout();
            let (x, line_top, line_height, rtl) =
                buffer_selection_endpoint(buffer, endpoint.offset)?;
            Some(Handle {
                span: span.id,
                left: is_start ^ crossed ^ rtl,
                coordinates: span.coordinates,
                x,
                line_top,
                line_height,
            })
        })
    }

    fn hit_handle(&self, point: PxPosition) -> Option<(Range<Endpoint>, bool, PxPosition)> {
        let range = self.range.as_ref()?.clone();
        for (index, handle) in self.handles().into_iter().enumerate() {
            let Some(handle) = handle else { continue };
            let transform = handle.coordinates.local_to_window;
            let local = transform.inverse_point(point);
            let center = handle.center();
            if (local.x - center.x).hypot(local.y - center.y) <= Dp(11.0).to_px().to_f32() {
                let caret = transform.map_point(PxPosition::from_f32_xy(
                    handle.x,
                    handle.line_top + handle.line_height / 2.0,
                ));
                return Some((range, index == 0, caret - point));
            }
        }
        None
    }

    fn select_all(&mut self) {
        self.range = self
            .spans
            .first()
            .zip(self.spans.last())
            .map(|(first, last)| {
                Endpoint {
                    span: first.id,
                    offset: 0,
                }..Endpoint {
                    span: last.id,
                    offset: last.text.len(),
                }
            });
    }
}

struct SelectionDrag {
    pointer: PointerId,
    point: PxPosition,
    origin: Range<Endpoint>,
    count: u8,
    scrolled: bool,
    handle: Option<(bool, PxPosition)>,
}

async fn select_with_pointer(
    mut scope: compost_ui::PointerInputScope,
    state: State<SelectionState>,
    focus: FocusRequester,
    scroll: Option<State<ScrollableController>>,
) {
    let mut previous: Option<(Instant, PxPosition, u8)> = None;
    let mut touch: Option<(PointerId, PxPosition, Instant)> = None;
    let mut drag: Option<SelectionDrag> = None;
    loop {
        let scroll_target = drag
            .as_ref()
            .and_then(|drag| scroll?.with(|scroll| scroll.selection_scroll_target(drag.point)));
        let next = if touch.is_some()
            || scroll_target.is_some()
            || drag.as_ref().is_some_and(|drag| drag.scrolled)
        {
            scope
                .await_pointer_event_or_frame(PointerEventPass::Main)
                .await
        } else {
            PointerWait::Event(scope.await_pointer_event(PointerEventPass::Main).await)
        };
        let event = match next {
            PointerWait::Event(event) => event,
            PointerWait::Frame(now) => {
                if let Some((pointer, point, started)) = touch
                    && now.saturating_duration_since(started) >= Duration::from_millis(500)
                {
                    touch = None;
                    if let Some(range) =
                        state.with(|selection| selection.hit_range(point, 2, false))
                    {
                        focus.request_focus();
                        state.with_mut(|state| {
                            state.range = Some(range.clone());
                            state.touch_selection = true;
                            state.active_touch = Some(pointer);
                            state.toolbar = None;
                        });
                        drag = Some(SelectionDrag {
                            pointer,
                            point,
                            origin: range,
                            count: 2,
                            scrolled: false,
                            handle: None,
                        });
                    }
                }
                if let Some(drag) = &mut drag {
                    update_drag(state, drag);
                    drag.scrolled = false;
                    if let Some((scroll, target)) = scroll.zip(scroll_target) {
                        scroll.with_mut(|scroll| scroll.set_scroll_position(target));
                        drag.scrolled = true;
                    }
                }
                continue;
            }
        };
        if event.is_cancelled() {
            if state.with(|state| state.active_touch.is_some()) {
                state.with_mut(|state| state.active_touch = None);
            }
            return;
        }
        for mut change in event.changes.iter().cloned() {
            match change.content {
                CursorEventContent::Pressed(PressKeyEventType::Left)
                    if event.is_pointer_inside() && !change.is_consumed() =>
                {
                    let Some(point) = change.position() else {
                        continue;
                    };
                    if change.pointer_id != MOUSE_POINTER_ID {
                        if let Some((range, handle, delta)) =
                            state.with(|selection| selection.hit_handle(point))
                        {
                            state.with_mut(|state| {
                                state.toolbar = None;
                                state.active_touch = Some(change.pointer_id);
                            });
                            drag = Some(SelectionDrag {
                                pointer: change.pointer_id,
                                point,
                                origin: range,
                                count: 1,
                                scrolled: false,
                                handle: Some((handle, delta)),
                            });
                            change.consume();
                        } else {
                            touch = Some((change.pointer_id, point, change.timestamp));
                        }
                        continue;
                    }
                    let count = previous
                        .filter(|(time, old, _)| {
                            change.timestamp.saturating_duration_since(*time)
                                <= Duration::from_millis(500)
                                && (point.x - old.x).abs() + (point.y - old.y).abs() <= 5.0
                        })
                        .map_or(1, |(_, _, count)| (count + 1).min(3));
                    let hit = state.with(|selection| selection.hit_range(point, count, false));
                    let Some(mut selection) = hit else {
                        if state.with(|selection| selection.range.is_some()) {
                            state.with_mut(|selection| selection.range = None);
                        }
                        continue;
                    };
                    if count == 1
                        && event.key_modifiers.shift_key()
                        && let Some(anchor) = state
                            .with(|selection| selection.range.as_ref().map(|range| range.start))
                    {
                        selection.start = anchor;
                    }
                    previous = Some((change.timestamp, point, count));
                    focus.request_focus();
                    state.with_mut(|state| {
                        state.range = Some(selection.clone());
                        state.touch_selection = false;
                        state.toolbar = None;
                    });
                    drag = Some(SelectionDrag {
                        pointer: change.pointer_id,
                        point,
                        origin: selection,
                        count,
                        scrolled: false,
                        handle: None,
                    });
                    change.consume();
                }
                CursorEventContent::Moved(point) if !change.is_consumed() => {
                    if touch.is_some_and(|(id, start, _)| {
                        id == change.pointer_id
                            && (point.x - start.x).hypot(point.y - start.y)
                                > compost_ui::Dp(18.0).to_px().to_f32()
                    }) {
                        touch = None;
                    }
                    if let Some(drag) = &mut drag
                        && drag.pointer == change.pointer_id
                    {
                        drag.point = point;
                        update_drag(state, drag);
                        change.consume();
                    }
                }
                CursorEventContent::Released(PressKeyEventType::Left) => {
                    if touch.is_some_and(|(id, ..)| id == change.pointer_id) {
                        touch = None;
                        if state.with(|state| state.range.is_some()) {
                            state.with_mut(|state| state.range = None);
                        }
                    }
                    if drag
                        .as_ref()
                        .is_some_and(|drag| drag.pointer == change.pointer_id)
                    {
                        if let Some(completed) = drag.take()
                            && completed.pointer != MOUSE_POINTER_ID
                            && state.with(|state| state.copy().is_some())
                        {
                            state.with_mut(|state| {
                                state.toolbar = Some(completed.point);
                                state.active_touch = None;
                            });
                        } else if state.with(|state| state.active_touch.is_some()) {
                            state.with_mut(|state| state.active_touch = None);
                        }
                        change.consume();
                    }
                }
                CursorEventContent::Released(PressKeyEventType::Right)
                    if change.pointer_id == MOUSE_POINTER_ID
                        && event.is_pointer_inside()
                        && !change.is_consumed() =>
                {
                    if let Some(point) = change.position()
                        && state.with(|state| state.nearest_span(point, false).is_some())
                    {
                        focus.request_focus();
                        state.with_mut(|state| state.toolbar = Some(point));
                        change.consume();
                    }
                }
                CursorEventContent::Scroll(_)
                    if drag
                        .as_ref()
                        .is_some_and(|drag| drag.pointer == change.pointer_id) =>
                {
                    change.consume();
                }
                _ => {}
            }
        }
    }
}

fn update_drag(state: State<SelectionState>, drag: &SelectionDrag) {
    let next = state.with(|state| {
        let point = drag
            .handle
            .map_or(drag.point, |(_, delta)| drag.point + delta);
        let target = state.hit_range(point, drag.count, true)?;
        if let Some((start, _)) = drag.handle {
            return Some(if start {
                target.start..drag.origin.end
            } else {
                drag.origin.start..target.end
            });
        }
        let backwards = state.position(target.start)? < state.position(drag.origin.start)?;
        Some(if backwards {
            drag.origin.end..target.start
        } else {
            drag.origin.start..target.end
        })
    });
    if let Some(next) = next
        && state.with(|state| state.range.as_ref() != Some(&next))
    {
        state.with_mut(|state| state.range = Some(next));
    }
}

#[derive(Clone, Copy)]
struct SelectionInput(State<SelectionState>);

impl PointerInputModifierNode for SelectionInput {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        if let Some(pointer) = self.0.with(|state| state.active_touch) {
            for change in input.pointer_changes {
                if change.pointer_id == pointer
                    && matches!(change.content, CursorEventContent::Scroll(_))
                {
                    change.consume();
                }
            }
        }
    }
}

impl ClipboardInputModifierNode for SelectionInput {
    fn on_clipboard_input(&self, mut input: ClipboardInput<'_>) {
        if matches!(input.action, ClipboardAction::Copy)
            && let Some(text) = self.0.with(SelectionState::copy)
        {
            input.write_text(text, || {});
        }
    }
}

impl KeyboardInputModifierNode for SelectionInput {
    fn on_keyboard_input(&self, mut input: KeyboardInput<'_>) {
        if !input.key_modifiers.control_key() && !input.key_modifiers.super_key() {
            return;
        }
        let mut handled = false;
        for event in &*input.keyboard_events {
            if !event.state.is_pressed() {
                continue;
            }
            if let Key::Character(key) = &event.logical_key {
                if key.eq_ignore_ascii_case("a") {
                    self.0.with_mut(SelectionState::select_all);
                    handled = true;
                }
                #[cfg(not(target_family = "wasm"))]
                if key.eq_ignore_ascii_case("c") {
                    if let Some(text) = self.0.with(SelectionState::copy) {
                        compost_platform::clipboard::set_text(&text);
                    }
                    handled = true;
                }
            }
        }
        if handled {
            input.block_keyboard();
        }
    }
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{
        MOUSE_POINTER_ID, PxPosition,
        accesskit::Role,
        clipboard::{ClipboardResponse, request_clipboard_action},
        testing::{TestProbe, UiTest},
    };

    use crate::{
        column::column,
        md3::{modifier::ModifierExt as _, text::text, theme::material_theme},
    };

    use super::*;

    #[compost]
    fn selectable_labels() {
        selection_container(|| {
            column().children(|| {
                text("αlpha green");
                text("café blue");
            });
        })
        .modifier(Modifier::new().fill_max_size());
    }

    fn copied_text(ui: &mut UiTest<'_>) -> Option<String> {
        let reply = TestProbe::new(None);
        let copied = reply.clone();
        ui.run(move || {
            request_clipboard_action(ClipboardAction::Copy, move |result| {
                if let ClipboardResponse::Write(write) = result {
                    copied.set(Some(write.text().to_owned()));
                    write.complete(true);
                }
            })
        });
        ui.frame();
        reply.get()
    }

    #[test]
    fn drag_across_static_labels_copies_in_visual_order_without_an_editor() {
        let mut ui = UiTest::new().viewport(260, 100).content(selectable_labels);
        ui.frame();
        let (_, first) = ui.accessibility_node("αlpha green");
        let (_, last) = ui.accessibility_node("café blue");
        assert_eq!(first.role(), Role::Label);
        assert_eq!(last.role(), Role::Label);
        let first = first.bounds().expect("first text bounds");
        let last = last.bounds().expect("last text bounds");
        let from = PxPosition::from_f32_xy(
            (first.x0 + 1.0) as f32,
            ((first.y0 + first.y1) / 2.0) as f32,
        );
        let to =
            PxPosition::from_f32_xy((last.x1 + 6.0) as f32, ((last.y0 + last.y1) / 2.0) as f32);
        ui.pointer_press(MOUSE_POINTER_ID, from, PressKeyEventType::Left);
        ui.frame();
        ui.pointer_move(MOUSE_POINTER_ID, to);
        ui.frame();
        ui.pointer_release(MOUSE_POINTER_ID, to, PressKeyEventType::Left);
        ui.frame();
        assert_eq!(
            copied_text(&mut ui).as_deref(),
            Some("αlpha green\ncafé blue")
        );
        let accessibility = ui.inspect_accessibility().expect("selection accessibility");
        assert!(
            !accessibility
                .reading_order()
                .any(|(_, node)| node.role() == Role::TextInput)
        );
    }

    #[test]
    fn repeated_clicks_select_word_then_paragraph_and_outside_click_clears() {
        let mut ui = UiTest::new().viewport(260, 100).content(selectable_labels);
        ui.frame();
        let (_, first) = ui.accessibility_node("αlpha green");
        let bounds = first.bounds().expect("text bounds");
        let point = PxPosition::from_f32_xy(
            (bounds.x0 + 8.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        ui.click_at(point);
        ui.click_at(point);
        assert_eq!(copied_text(&mut ui).as_deref(), Some("αlpha"));
        ui.click_at(point);
        assert_eq!(copied_text(&mut ui).as_deref(), Some("αlpha green"));
        ui.click_at(PxPosition::from_f32_xy(240.0, 90.0));
        assert_eq!(copied_text(&mut ui), None);
    }

    #[test]
    fn touch_hold_selects_a_word_and_releases_to_selection_actions() {
        let mut ui = UiTest::new()
            .viewport(260, 100)
            .content(|| material_theme().child(selectable_labels));
        ui.advance(std::time::Duration::from_secs(60));
        let (_, first) = ui.accessibility_node("αlpha green");
        let bounds = first.bounds().expect("text bounds");
        let point = PxPosition::from_f32_xy(
            (bounds.x0 + 8.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        ui.touch_start(1, point);
        ui.frame();
        ui.advance(std::time::Duration::from_millis(499));
        assert_eq!(copied_text(&mut ui), None);
        ui.advance(std::time::Duration::from_millis(1));
        assert_eq!(copied_text(&mut ui).as_deref(), Some("αlpha"));
        ui.touch_end(1);
        ui.frames(2);
        ui.on_node_with_label("Copy").assert_exists();
        ui.on_node_with_label("Select all").assert_exists();
        let (_, action) = ui.accessibility_node("Select all");
        let action = action.bounds().expect("select all action");
        ui.click_at(PxPosition::from_f32_xy(
            ((action.x0 + action.x1) / 2.0) as f32,
            ((action.y0 + action.y1) / 2.0) as f32,
        ));
        assert_eq!(
            copied_text(&mut ui).as_deref(),
            Some("αlpha green\ncafé blue")
        );
    }

    #[compost]
    fn scrollable_labels(probe: TestProbe<Option<State<ScrollableController>>>) {
        let scroll = remember(ScrollableController::new);
        probe.set(Some(scroll));
        selection_container(move || {
            text("first row\nsecond row\nthird row\nfourth row\nfifth row\nlast row")
                .modifier(Modifier::new().height(Dp(48.0)).vertical_scroll(scroll));
        })
        .modifier(Modifier::new().fill_max_size())
        .scroll_controller(scroll);
    }

    #[test]
    fn stationary_drag_past_viewport_scrolls_until_release() {
        let probe = TestProbe::new(None);
        let mut ui = UiTest::new()
            .viewport(160, 130)
            .content(|| scrollable_labels(probe.clone()));
        ui.frame();
        let scroll = probe.get().expect("scroll controller");
        let from = PxPosition::from_f32_xy(1.0, 8.0);
        let beyond = PxPosition::from_f32_xy(40.0, 90.0);
        ui.pointer_press(MOUSE_POINTER_ID, from, PressKeyEventType::Left);
        ui.frame();
        ui.pointer_move(MOUSE_POINTER_ID, beyond);
        ui.frames(6);
        let position = ui.run(|| scroll.with(|scroll| scroll.child_position()));
        assert!(position.y < 0.0, "holding beyond the edge must scroll");
        ui.pointer_release(MOUSE_POINTER_ID, beyond, PressKeyEventType::Left);
        ui.frames(4);
        assert_eq!(
            ui.run(|| scroll.with(|scroll| scroll.child_position())),
            position
        );
        assert!(copied_text(&mut ui).is_some_and(|text| text.contains("last")));
    }
}
