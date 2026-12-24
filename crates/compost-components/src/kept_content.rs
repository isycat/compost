//! One of several contents at a time, each as it was left when it shows again.
//!
//! ## Usage
//!
//! Switch between the pages of an application without losing their scroll or what was chosen in them.

use std::hash::Hash;

use compost_ui::{
    LayoutPolicy, LayoutResult, MeasurementError, Modifier, PxPosition, RenderSlotWith, compost,
    key,
    layout::{MeasureScope, layout},
    remember,
};

use crate::boxed::boxed;

/// # kept_content
///
/// Renders the content of one key and keeps the state of those it showed before.
///
/// ## Usage
///
/// Show the page that a navigation bar or a set of tabs is at.
///
/// ## Parameters
///
/// - `at` — whose content shows.
/// - `content` — renders the content of a key.
/// - `modifier` — modifier chain applied to the container.
///
/// ## Examples
///
/// ```
/// use compost_components::{kept_content::kept_content, md3::text::text};
/// use compost_ui::compost;
///
/// #[compost]
/// fn pages(at: usize) {
///     kept_content(at, |page: usize| text(format!("Page {page}")));
/// }
/// ```
#[compost]
pub fn kept_content<K: Clone + PartialEq + Hash + 'static>(
    at: K,
    content: RenderSlotWith<K>,
    modifier: Option<Modifier>,
) {
    let visited = remember(Vec::new);
    if !visited.with(|visited: &Vec<K>| visited.contains(&at)) {
        visited.with_mut(|visited| visited.push(at.clone()));
    }
    let all = visited.get();
    let shown = all.iter().position(|one| *one == at).unwrap_or(0);
    layout(Only(shown))
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            for one in &all {
                key(one.clone(), || {
                    let one = one.clone();
                    boxed().children(move || content.render(one.clone()));
                });
            }
        });
}

/// Measures and places one of its children.
#[derive(Clone, Copy, PartialEq)]
struct Only(usize);

impl LayoutPolicy for Only {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let given = *scope.parent_constraint().as_ref();
        let child = scope.children()[self.0];
        let size = child.measure(scope, &given)?.size();
        let mut result = LayoutResult::new(size);
        result.place_child(child, PxPosition::ZERO);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::testing::UiTest;

    use super::*;
    use crate::spacer::spacer;
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};

    #[test]
    fn content_shows_again_as_it_was_left() {
        let ui = UiTest::new().viewport(100, 100);
        let (at, next) = (ui.state('a'), ui.state(10.0));
        let mut ui = ui.content(move || {
            boxed().children(move || {
                kept_content(at.get(), move |_: char| {
                    let width = remember(|| next.get()).get();
                    spacer()
                        .modifier(Modifier::new().size(compost_ui::Dp(width), compost_ui::Dp(5.0)));
                })
                .modifier(Modifier::new().semantics(SemanticsArgs {
                    test_tag: Some("shown".into()),
                    ..SemanticsArgs::default()
                }));
            });
        });
        ui.frame().node("shown").width(10);
        ui.run(|| next.set(20.0));
        ui.run(|| at.set('b'));
        ui.frames(2);
        ui.frame().node("shown").width(20);
        ui.run(|| at.set('a'));
        ui.frames(2);
        ui.frame().node("shown").width(10);
    }
}
