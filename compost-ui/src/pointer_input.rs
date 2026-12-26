//! Asynchronous pointer input for modifier-owned gesture tasks.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::Pin,
    rc::{Rc, Weak},
    task::{Context, Poll, Waker},
};

use futures_util::future::{Either, select};
use rustc_hash::FxHashMap;

use crate::{
    CursorEventContent, Modifier, PointerChange, PointerEventPass, PointerId, PointerInput,
    PressKeyEventType,
    modifier::{BuildModifierNode, ModifierBuildContext, PointerInputModifierNode},
};

/// A pointer event delivered to an asynchronous pointer-input task.
///
/// The changes retain the live consumption transaction for the dispatch pass
/// that produced them. Calling [`PointerChange::consume`] therefore affects
/// handlers that run later in that pass.
#[derive(Clone, Debug)]
pub struct PointerEvent {
    /// Dispatch pass in which this event was observed.
    pub pass: PointerEventPass,
    /// Pointer changes observed by the modifier.
    pub changes: Vec<PointerChange>,
    /// Cursor position in the modifier's local coordinate space.
    pub cursor_position: Option<crate::PxPosition>,
    /// Absolute cursor position sampled for the dispatch.
    pub window_cursor_position: Option<crate::PxPosition>,
    /// Measured local size of the node that received the event.
    pub size: crate::PxSize,
    /// Maps local positions and vectors to window coordinates.
    pub local_to_window: crate::LocalToWindow,
    /// Keyboard modifiers sampled with this pointer event.
    pub key_modifiers: winit::keyboard::ModifiersState,
    commands: Rc<PointerDispatchCommands>,
    touch_padding: crate::PxPosition,
    cancelled: bool,
    pressed: Rc<[(PointerId, PressKeyEventType)]>,
    crossed: Option<bool>,
}

impl PointerEvent {
    /// Whether `button` of any pointer is held as this event arrives, counting a press
    /// that it carries.
    pub fn is_pressed(&self, button: PressKeyEventType) -> bool {
        self.pressed.iter().any(|(_, held)| *held == button)
    }

    /// Whether it carries a press.
    pub fn is_press(&self) -> bool {
        self.carries(|content| matches!(content, CursorEventContent::Pressed(_)))
    }

    /// Whether it carries a release.
    pub fn is_release(&self) -> bool {
        self.carries(|content| matches!(content, CursorEventContent::Released(_)))
    }

    /// Whether it carries a movement.
    pub fn is_move(&self) -> bool {
        self.carries(|content| matches!(content, CursorEventContent::Moved(_)))
    }

    /// Whether it carries a turn of the wheel or another scroll.
    pub fn is_scroll(&self) -> bool {
        self.carries(|content| matches!(content, CursorEventContent::Scroll(_)))
    }

    /// Whether the pointer comes over this modifier's bounds with it.
    pub fn is_enter(&self) -> bool {
        self.crossed == Some(true)
    }

    /// Whether the pointer leaves this modifier's bounds with it.
    pub fn is_exit(&self) -> bool {
        self.crossed == Some(false)
    }

    fn carries(&self, what: impl Fn(&CursorEventContent) -> bool) -> bool {
        self.changes.iter().any(|change| what(&change.content))
    }

    /// Whether another handler has taken any of its changes.
    pub fn is_consumed(&self) -> bool {
        self.changes.iter().any(PointerChange::is_consumed)
    }

    /// Takes all its changes, so that handlers after this one leave them.
    pub fn consume(&mut self) {
        self.changes.iter_mut().for_each(PointerChange::consume);
    }

    /// Returns whether the sample lies inside this modifier's local bounds. For a finger these are at least 48 dp wide
    /// and high.
    pub fn is_pointer_inside(&self) -> bool {
        self.cursor_position.is_some_and(|position| {
            let beside = self.touch_padding;
            position.x >= -beside.x
                && position.y >= -beside.y
                && position.x < self.size.width.to_f32() + beside.x
                && position.y < self.size.height.to_f32() + beside.y
        })
    }

    fn cancelled(pass: PointerEventPass) -> Self {
        Self {
            pass,
            changes: Vec::new(),
            cursor_position: None,
            window_cursor_position: None,
            size: crate::PxSize::ZERO,
            touch_padding: crate::PxPosition::ZERO,
            local_to_window: crate::LocalToWindow::IDENTITY,
            key_modifiers: winit::keyboard::ModifiersState::empty(),
            commands: Rc::new(PointerDispatchCommands::default()),
            cancelled: true,
            pressed: Rc::default(),
            crossed: None,
        }
    }

    /// Returns whether the modifier was detached while waiting for input.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Blocks non-scroll propagation without consuming the changes or cancelling
    /// descendant gestures.
    pub fn block_cursor(&self) {
        self.commands.block_cursor.set(true);
    }

    /// Starts a system window drag for the current press.
    pub fn drag_window(&self) {
        self.commands.drag_window.set(true);
    }

    /// Requests the input method to open for this pointer dispatch.
    pub fn show_ime(&self, request: crate::ImeRequest) {
        *self.commands.ime_request.borrow_mut() = Some((request, true));
    }

    /// Updates the input method state without requesting it to open.
    pub fn update_ime(&self, request: crate::ImeRequest) {
        *self.commands.ime_request.borrow_mut() = Some((request, false));
    }

    /// Publishes the scroll remainder for a pointer so ancestor handlers in
    /// this dispatch pass observe the updated delta.
    pub fn set_scroll_remainder(
        &self,
        pointer_id: PointerId,
        remainder: crate::ScrollEventContent,
    ) {
        self.commands
            .scroll_remainders
            .borrow_mut()
            .insert(pointer_id, remainder);
    }
}

#[derive(Debug, Default)]
struct PointerDispatchCommands {
    block_cursor: Cell<bool>,
    drag_window: Cell<bool>,
    scroll_remainders: RefCell<FxHashMap<PointerId, crate::ScrollEventContent>>,
    ime_request: RefCell<Option<(crate::ImeRequest, bool)>>,
}

/// A press together with the local position at which it was observed.
#[derive(Clone, Debug)]
pub struct PointerDown {
    /// The underlying pointer change.
    pub change: PointerChange,
    /// Window position of the press, when available.
    pub position: Option<crate::PxPosition>,
    /// Local position of the press, when available.
    pub local_position: Option<crate::PxPosition>,
    /// Measured local size of the node that received the press.
    pub size: crate::PxSize,
    /// Coordinate transform at the press sample.
    pub local_to_window: crate::LocalToWindow,
    /// Keyboard modifiers held with the press.
    pub key_modifiers: winit::keyboard::ModifiersState,
    commands: Rc<PointerDispatchCommands>,
}

impl PointerDown {
    /// Takes the press, so that handlers after this one leave it.
    pub fn consume(&mut self) {
        self.change.consume();
    }

    /// Blocks non-scroll propagation without consuming the changes or cancelling
    /// descendant gestures.
    pub fn block_cursor(&self) {
        self.commands.block_cursor.set(true);
    }

    /// Starts a system window drag for the current press.
    pub fn drag_window(&self) {
        self.commands.drag_window.set(true);
    }

    /// Publishes the scroll remainder for a pointer so ancestor handlers in
    /// this dispatch pass observe the updated delta.
    pub fn set_scroll_remainder(
        &self,
        pointer_id: PointerId,
        remainder: crate::ScrollEventContent,
    ) {
        self.commands
            .scroll_remainders
            .borrow_mut()
            .insert(pointer_id, remainder);
    }

    /// Requests the input method to open for this pointer dispatch.
    pub fn show_ime(&self, request: crate::ImeRequest) {
        *self.commands.ime_request.borrow_mut() = Some((request, true));
    }

    /// Updates the input method state without requesting it to open.
    pub fn update_ime(&self, request: crate::ImeRequest) {
        *self.commands.ime_request.borrow_mut() = Some((request, false));
    }
}

/// One step of a pointer that [`PointerInputScope::drag`] follows.
#[derive(Debug)]
pub struct PointerDrag<'a> {
    /// Where the pointer is, in the modifier's local coordinates.
    pub position: crate::PxPosition,
    /// How far it has moved since the step before, in local units. It keeps to the
    /// window, so what is dragged may move along under the pointer.
    pub position_change: crate::PxPosition,
    /// The keyboard modifiers held now.
    pub key_modifiers: winit::keyboard::ModifiersState,
    event: &'a mut PointerEvent,
}

impl PointerDrag<'_> {
    /// Takes the movement, so that handlers after this one leave it.
    pub fn consume(&mut self) {
        self.event.consume();
    }
}

/// Controls whether [`PointerInputScope::await_first_down`] accepts consumed
/// press changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DownRequirement {
    /// Accept both consumed and unconsumed presses.
    Any,
    /// Accept only presses that are still unconsumed.
    Unconsumed,
}

/// Result of waiting for a pointer to be released or cancelled.
#[derive(Clone, Debug)]
pub enum GestureEnd {
    /// The requested pointer was released.
    Released(PointerChange),
    /// The gesture was cancelled before release.
    Cancelled,
}

/// Result of [`PointerInputScope::await_pointer_event_or_frame`].
#[derive(Clone, Debug)]
pub enum PointerWait {
    /// A pointer event arrived first.
    Event(PointerEvent),
    /// The frame clock advanced first, at this frame time.
    Frame(crate::time::Instant),
}

/// Result of waiting for a long press.
#[derive(Clone, Debug)]
pub enum LongPressResult {
    /// The timeout elapsed while the pointer remained active.
    Triggered {
        /// Last known pointer position when the timeout elapsed.
        position: Option<crate::PxPosition>,
    },
    /// The pointer was released before the timeout.
    Released(PointerChange),
    /// The gesture was cancelled.
    Cancelled,
}

#[derive(Default)]
pub(crate) struct PointerEventQueue {
    event: RefCell<Option<PointerEvent>>,
    pressed: RefCell<Vec<(PointerId, PressKeyEventType)>>,
    waiter: RefCell<Option<Waker>>,
    pass: Cell<Option<PointerEventPass>>,
    cancelled: Cell<bool>,
    over: Cell<bool>,
    crossed: Cell<Option<bool>>,
}

impl PointerEventQueue {
    fn publish(&self, event: PointerEvent) {
        if self.pass.get() != Some(event.pass) {
            return;
        }
        *self.event.borrow_mut() = Some(event);
        if let Some(waker) = self.waiter.borrow_mut().take() {
            waker.wake();
        }
    }

    fn cancel(&self) {
        self.cancelled.set(true);
        if let Some(waker) = self.waiter.borrow_mut().take() {
            waker.wake();
        }
    }
}

type CursorIcon = winit::window::CursorIcon;

#[derive(Default)]
struct MouseCaptureSlot(RefCell<Weak<MouseCaptureInner>>);

pub(crate) struct MouseCaptureInner {
    pub(crate) node: crate::NodeId,
    cursor: Cell<CursorIcon>,
    cancelled: Cell<bool>,
}

/// Keeps routing mouse samples to a gesture after its initiating button is released.
pub struct MouseCapture(Rc<MouseCaptureInner>);

impl MouseCapture {
    /// Sets the cursor for the lifetime of the capture.
    pub fn set_cursor(&self, cursor: CursorIcon) {
        self.0.cursor.set(cursor);
    }

    /// Returns whether the window has lost focus since the capture began.
    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.get()
    }
}

pub(crate) fn mouse_capture() -> Option<Rc<MouseCaptureInner>> {
    crate::local_runtime_resource::<MouseCaptureSlot>()
        .0
        .borrow()
        .upgrade()
}

pub(crate) fn captured_mouse_cursor() -> Option<CursorIcon> {
    mouse_capture()
        .filter(|capture| !capture.cancelled.get())
        .map(|capture| capture.cursor.get())
}

pub(crate) fn cancel_mouse_capture() {
    if let Some(capture) = mouse_capture() {
        capture.cancelled.set(true);
    }
}

/// A node-local asynchronous pointer event scope.
///
/// The scope is created by [`Modifier::pointer_input`] or
/// [`Modifier::pointer_input_once`]. It is local to the UI session and is
/// cancelled automatically when its modifier is detached or restarted.
pub struct PointerInputScope {
    queue: Rc<PointerEventQueue>,
    navigation_down: Option<(PointerId, PressKeyEventType)>,
}

impl PointerInputScope {
    pub(crate) fn new(queue: Rc<PointerEventQueue>) -> Self {
        Self {
            queue,
            navigation_down: None,
        }
    }

    fn matches_gesture_button(&self, change: &PointerChange) -> bool {
        match self.navigation_down {
            Some((pointer, button)) if pointer == change.pointer_id => match change.content {
                CursorEventContent::Pressed(value)
                | CursorEventContent::Released(value)
                | CursorEventContent::Cancelled(value) => value == button,
                _ => true,
            },
            _ => !change.content.is_navigation_button(),
        }
    }

    /// Routes subsequent mouse samples to this gesture and overrides the viewport
    /// cursor until the returned capture is dropped. Call from a pointer sample.
    pub fn capture_mouse(&self, cursor: CursorIcon) -> Option<MouseCapture> {
        let slot = crate::local_runtime_resource::<MouseCaptureSlot>();
        let mut slot = slot.0.borrow_mut();
        if slot.upgrade().is_some() {
            return None;
        }
        let inner = Rc::new(MouseCaptureInner {
            node: crate::runtime::current_node_id()?,
            cursor: Cell::new(cursor),
            cancelled: Cell::new(false),
        });
        *slot = Rc::downgrade(&inner);
        Some(MouseCapture(inner))
    }

    /// Waits for the next event delivered in `pass`.
    pub async fn await_pointer_event(&mut self, pass: PointerEventPass) -> PointerEvent {
        AwaitPointerEvent {
            queue: self.queue.clone(),
            pass,
        }
        .await
    }

    /// Waits for an event in `pass` until the session clock reaches `deadline`.
    /// Returns an available event first when both are ready.
    pub async fn await_pointer_event_until(
        &mut self,
        pass: PointerEventPass,
        deadline: crate::time::Instant,
    ) -> Option<PointerEvent> {
        let event = std::pin::pin!(self.await_pointer_event(pass));
        let timeout = std::pin::pin!(crate::time::sleep_until(deadline));
        match select(event, timeout).await {
            Either::Left((event, _)) => Some(event),
            Either::Right(_) => None,
        }
    }

    /// Waits for the next event in `pass`, or for the next frame if none
    /// arrives first. Use it while a gesture keeps acting without new input,
    /// such as auto-scrolling a drag selection held past an edge.
    pub async fn await_pointer_event_or_frame(&mut self, pass: PointerEventPass) -> PointerWait {
        let event = AwaitPointerEvent {
            queue: self.queue.clone(),
            pass,
        };
        let frame = std::pin::pin!(crate::with_frame_time(|now| now));
        match select(event, frame).await {
            Either::Left((event, _)) => PointerWait::Event(event),
            Either::Right((now, _)) => PointerWait::Frame(now),
        }
    }

    /// Waits for a press matching `button` and `requirement`.
    /// Navigation buttons must be requested explicitly.
    pub async fn await_first_down(
        &mut self,
        pass: PointerEventPass,
        button: Option<PressKeyEventType>,
        requirement: DownRequirement,
    ) -> Option<PointerDown> {
        loop {
            let event = self.await_pointer_event(pass).await;
            if event.is_cancelled() {
                return None;
            }
            if let Some(down) = self.first_down(event, button, requirement) {
                return Some(down);
            }
        }
    }

    /// The press of `button` in an `event` awaited otherwise, if it carries one that
    /// [`await_first_down`](Self::await_first_down) would have answered with.
    pub fn down_in(
        &mut self,
        event: PointerEvent,
        button: PressKeyEventType,
        requirement: DownRequirement,
    ) -> Option<PointerDown> {
        self.first_down(event, Some(button), requirement)
    }

    fn first_down(
        &mut self,
        event: PointerEvent,
        button: Option<PressKeyEventType>,
        requirement: DownRequirement,
    ) -> Option<PointerDown> {
        if !event.is_pointer_inside() {
            return None;
        }
        let change = event.changes.into_iter().find(|change| {
            matches!(change.content, CursorEventContent::Pressed(value)
                if button.map_or(!change.content.is_navigation_button(), |button| button == value))
                && (requirement == DownRequirement::Any || !change.is_consumed())
        })?;
        self.navigation_down = match change.content {
            CursorEventContent::Pressed(value) if change.content.is_navigation_button() => {
                Some((change.pointer_id, value))
            }
            _ => None,
        };
        Some(PointerDown {
            position: change.position().or(event.window_cursor_position),
            change,
            local_position: event.cursor_position,
            size: event.size,
            local_to_window: event.local_to_window,
            key_modifiers: event.key_modifiers,
            commands: event.commands,
        })
    }

    /// Waits for `pointer_id` to be released, returning cancellation for any
    /// other terminal condition.
    pub async fn wait_for_up_or_cancellation(
        &mut self,
        pass: PointerEventPass,
        pointer_id: PointerId,
    ) -> GestureEnd {
        loop {
            let event = self.await_pointer_event(pass).await;
            if event.is_cancelled() {
                return GestureEnd::Cancelled;
            }
            for change in event.changes {
                if change.pointer_id != pointer_id || !self.matches_gesture_button(&change) {
                    continue;
                }
                match change.content {
                    CursorEventContent::Released(_) => return GestureEnd::Released(change),
                    CursorEventContent::Cancelled(_) => return GestureEnd::Cancelled,
                    _ => {}
                }
            }
        }
    }

    /// Consumes subsequent changes for `pointer_id` until release or
    /// cancellation.
    pub async fn consume_until_up(
        &mut self,
        pass: PointerEventPass,
        pointer_id: PointerId,
    ) -> GestureEnd {
        loop {
            let event = self.await_pointer_event(pass).await;
            if event.is_cancelled() {
                return GestureEnd::Cancelled;
            }
            for mut change in event.changes {
                if change.pointer_id != pointer_id || !self.matches_gesture_button(&change) {
                    continue;
                }
                match change.content {
                    CursorEventContent::Released(_) => {
                        change.consume();
                        return GestureEnd::Released(change);
                    }
                    CursorEventContent::Cancelled(_) => return GestureEnd::Cancelled,
                    _ => change.consume(),
                }
            }
        }
    }

    /// Follows the pointer that went `down` until its last button is let go, and tells
    /// `on_drag` of each movement. Answers whether it came to that, and not to its
    /// being taken by another handler or cancelled.
    pub async fn drag(
        &mut self,
        down: &PointerDown,
        mut on_drag: impl FnMut(&mut PointerDrag<'_>),
    ) -> bool {
        let pointer = down.change.pointer_id;
        let mut last = down.position;
        loop {
            let mut event = self.await_pointer_event(PointerEventPass::Main).await;
            if event.is_cancelled() {
                return false;
            }
            let own = event
                .changes
                .iter()
                .filter(|change| change.pointer_id == pointer);
            let (mut any, mut taken, mut ended) = (false, false, false);
            for change in own {
                any = true;
                taken |= change.is_consumed();
                match change.content {
                    CursorEventContent::Cancelled(_) => return false,
                    CursorEventContent::Released(_) => ended = true,
                    _ => {}
                }
            }
            if !any {
                continue;
            }
            let at = event.window_cursor_position;
            if let (Some(at), Some(from)) = (at, last)
                && at != from
            {
                if taken {
                    return false;
                }
                last = Some(at);
                let change = PointerDrag {
                    position: event.local_to_window.inverse_point(at),
                    position_change: event.local_to_window.inverse_vector(at - from),
                    key_modifiers: event.key_modifiers,
                    event: &mut event,
                };
                on_drag(&mut { change });
            }
            if ended && !event.pressed.iter().any(|(held, _)| *held == pointer) {
                return !taken;
            }
        }
    }

    /// Waits until the pointer moves beyond `slop`, is released, or is
    /// cancelled. The returned displacement is measured from `down`.
    pub async fn await_touch_slop_or_cancellation(
        &mut self,
        pass: PointerEventPass,
        down: &PointerDown,
        slop: f32,
    ) -> Option<(PointerChange, f32, f32)> {
        let start = down.position?;
        loop {
            let event = self.await_pointer_event(pass).await;
            if event.is_cancelled() {
                return None;
            }
            for change in event.changes {
                if change.pointer_id != down.change.pointer_id
                    || !self.matches_gesture_button(&change)
                {
                    continue;
                }
                if change.is_consumed() {
                    return None;
                }
                match change.content {
                    CursorEventContent::Moved(position) => {
                        let dx = position.x - start.x;
                        let dy = position.y - start.y;
                        if dx.hypot(dy) >= slop {
                            return Some((change, dx, dy));
                        }
                    }
                    CursorEventContent::Released(_)
                    | CursorEventContent::Cancelled(_)
                    | CursorEventContent::Scroll(_) => {
                        return None;
                    }
                    _ => {}
                }
            }
        }
    }

    /// Waits for a release, cancellation, or a frame-clock timeout.
    pub async fn await_long_press_or_cancellation(
        &mut self,
        pass: PointerEventPass,
        down: &PointerDown,
        timeout: std::time::Duration,
        slop: f32,
    ) -> LongPressResult {
        let deadline = down.change.timestamp + timeout;
        let mut position = down.position;
        let mut next_pass = pass;
        loop {
            let Some(event) = self.await_pointer_event_until(next_pass, deadline).await else {
                return LongPressResult::Triggered { position };
            };
            if event.is_cancelled() {
                return LongPressResult::Cancelled;
            }
            let within = event.is_pointer_inside();
            next_pass = if event.pass == PointerEventPass::Final {
                pass
            } else {
                PointerEventPass::Final
            };
            for change in event.changes {
                if change.pointer_id != down.change.pointer_id
                    || !self.matches_gesture_button(&change)
                {
                    continue;
                }
                if change.is_consumed() || change.is_scroll_claimed() || !within {
                    return LongPressResult::Cancelled;
                }
                if let Some(point) = change.position() {
                    position = Some(point);
                    if down
                        .position
                        .is_some_and(|start| start.distance_to(point) > slop)
                    {
                        return LongPressResult::Cancelled;
                    }
                }
                match change.content {
                    CursorEventContent::Released(_) => return LongPressResult::Released(change),
                    CursorEventContent::Cancelled(_) => return LongPressResult::Cancelled,
                    _ => {}
                }
            }
        }
    }

    /// Runs `detector` repeatedly, waiting for all observed buttons and pointers
    /// to lift before starting the next gesture.
    pub async fn await_each_gesture<F, Fut>(&mut self, mut detector: F)
    where
        F: FnMut(PointerInputScope) -> Fut,
        Fut: Future<Output = ()>,
    {
        loop {
            detector(PointerInputScope::new(self.queue.clone())).await;
            if self.queue.cancelled.get() {
                return;
            }
            while !self.queue.pressed.borrow().is_empty() {
                if self
                    .await_pointer_event(PointerEventPass::Final)
                    .await
                    .is_cancelled()
                {
                    return;
                }
            }
        }
    }
}

struct AwaitPointerEvent {
    queue: Rc<PointerEventQueue>,
    pass: PointerEventPass,
}

impl Drop for AwaitPointerEvent {
    fn drop(&mut self) {
        self.queue.pass.set(None);
        self.queue.waiter.borrow_mut().take();
    }
}

impl Future for AwaitPointerEvent {
    type Output = PointerEvent;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if this.queue.cancelled.get() {
            return Poll::Ready(PointerEvent::cancelled(this.pass));
        }
        if let Some(event) = this.queue.event.borrow_mut().take() {
            return Poll::Ready(event);
        }
        this.queue.pass.set(Some(this.pass));
        *this.queue.waiter.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
    }
}

struct PointerInputRuntime<K> {
    key: K,
    queue: Rc<PointerEventQueue>,
    task: Rc<RefCell<Option<crate::Task>>>,
}

impl<K> Drop for PointerInputRuntime<K> {
    fn drop(&mut self) {
        // The build slot owns the detector. Its materialized nodes can detach
        // during a full tree rebuild while the same slot is still in use.
        self.queue.cancel();
        self.task.borrow_mut().take();
    }
}

impl<K: PartialEq> PointerInputRuntime<K> {
    fn restart<F, Fut>(&mut self, key: K, detector: &F)
    where
        F: Fn(PointerInputScope) -> Fut,
        Fut: Future<Output = ()> + 'static,
    {
        self.queue.cancel();
        self.task.borrow_mut().take();
        self.queue = Rc::default();
        self.key = key;
        self.task = Rc::new(RefCell::new(Some(crate::spawn_local(detector(
            PointerInputScope::new(self.queue.clone()),
        )))));
    }
}

pub(crate) struct PointerInputSource<K, F> {
    key: K,
    detector: Rc<F>,
}

impl<K, F> PointerInputSource<K, F> {
    pub(crate) fn new(key: K, detector: F) -> Self {
        Self {
            key,
            detector: Rc::new(detector),
        }
    }
}

impl<K, F, Fut> BuildModifierNode for PointerInputSource<K, F>
where
    K: PartialEq + Clone + 'static,
    F: Fn(PointerInputScope) -> Fut + 'static,
    Fut: Future<Output = ()> + 'static,
{
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let key = self.key.clone();
        let detector = self.detector.clone();
        let state = context.state(|| {
            let queue = Rc::<PointerEventQueue>::default();
            let task = crate::spawn_local(detector(PointerInputScope::new(queue.clone())));
            PointerInputRuntime {
                key: key.clone(),
                queue,
                task: Rc::new(RefCell::new(Some(task))),
            }
        });
        crate::runtime::mark_running(state);
        state.with_mut(|runtime| {
            if runtime.key != key {
                runtime.restart(key.clone(), detector.as_ref());
            }
        });
        let queue = state.with(|runtime| runtime.queue.clone());
        let task = state.with(|runtime| runtime.task.clone());
        Some(
            Modifier::new()
                .push_pointer_preview_input(PointerInputTask {
                    task: task.clone(),
                    queue: queue.clone(),
                })
                .push_pointer_input(PointerInputTask {
                    task: task.clone(),
                    queue: queue.clone(),
                })
                .push_pointer_final_input(PointerInputTask { task, queue }),
        )
    }
}

struct PointerInputTask {
    task: Rc<RefCell<Option<crate::Task>>>,
    queue: Rc<PointerEventQueue>,
}

impl PointerInputModifierNode for PointerInputTask {
    fn receives_consumed(&self) -> bool {
        true
    }

    fn on_pointer_input(&self, mut input: PointerInput<'_>) {
        if input.pass == PointerEventPass::Initial {
            let over = input.cursor_position_rel.is_some_and(|at| {
                at.x >= 0.0
                    && at.y >= 0.0
                    && at.x < input.computed_data.width.to_f32()
                    && at.y < input.computed_data.height.to_f32()
            });
            let was = self.queue.over.replace(over);
            self.queue.crossed.set((was != over).then_some(over));
            let mut pressed = self.queue.pressed.borrow_mut();
            for change in input.pointer_changes.iter() {
                if change.content.is_navigation_button() {
                    continue;
                }
                match change.content {
                    CursorEventContent::Pressed(button) => {
                        let key = (change.pointer_id, button);
                        if !pressed.contains(&key) {
                            pressed.push(key);
                        }
                    }
                    CursorEventContent::Released(button)
                    | CursorEventContent::Cancelled(button) => {
                        pressed.retain(|key| *key != (change.pointer_id, button));
                    }
                    _ => {}
                }
            }
        }
        let task = self.task.borrow();
        let Some(task) = task.as_ref() else {
            return;
        };
        crate::async_dispatch::poll_now(task);
        if self.queue.pass.get() != Some(input.pass) {
            return;
        }
        let commands = Rc::new(PointerDispatchCommands::default());
        let event = PointerEvent {
            pass: input.pass,
            changes: input.pointer_changes.clone(),
            cursor_position: input.cursor_position_rel,
            window_cursor_position: input.cursor_position_abs(),
            size: crate::PxSize::new(input.computed_data.width, input.computed_data.height),
            touch_padding: input.touch_padding,
            local_to_window: input.local_to_window,
            key_modifiers: input.key_modifiers,
            commands: commands.clone(),
            cancelled: false,
            pressed: self.queue.pressed.borrow().as_slice().into(),
            crossed: self.queue.crossed.get(),
        };
        self.queue.publish(event);
        crate::async_dispatch::poll_now(task);
        self.queue.event.borrow_mut().take();
        if commands.drag_window.get() {
            input.drag_window();
        }
        if commands.block_cursor.get() {
            input.block_cursor();
        }
        for change in input.pointer_changes.iter_mut() {
            if let Some(remainder) = commands.scroll_remainders.borrow().get(&change.pointer_id)
                && let CursorEventContent::Scroll(scroll) = &change.content
            {
                if scroll != remainder {
                    change.claim_scroll();
                }
                change.content = CursorEventContent::Scroll(remainder.clone());
            }
        }
        if let Some((request, show)) = commands.ime_request.borrow_mut().take() {
            let mut ime = input.ime_session();
            if show {
                ime.show(request);
            } else {
                ime.update(request);
            }
        }
    }
}
