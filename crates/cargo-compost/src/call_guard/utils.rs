use std::collections::HashSet;

use ra_ap_base_db::{Crate, all_crates};
use ra_ap_ide::RootDatabase;
use ra_ap_syntax::ast::{self, HasName};

use super::types::CompostRuntimeApi;

pub(crate) fn param_name(param: &ast::Param) -> Option<String> {
    let ast::Pat::IdentPat(pat) = param.pat()? else {
        return None;
    };
    pat.name().map(|name| name.text().to_string())
}

pub(crate) fn expr_path(expr: &ast::Expr) -> Option<ast::Path> {
    match expr {
        ast::Expr::PathExpr(path_expr) => path_expr.path(),
        _ => None,
    }
}

pub(crate) fn path_text(path: &ast::Path) -> String {
    path.segments()
        .filter_map(|segment| segment.name_ref().map(|name| name.text().to_string()))
        .collect::<Vec<_>>()
        .join("::")
}

pub(crate) fn path_last_segment(path: &ast::Path) -> Option<String> {
    path.segments()
        .last()
        .and_then(|segment| segment.name_ref())
        .map(|name| name.text().to_string())
}

pub(crate) fn is_internal_runtime_name(name: &str) -> bool {
    matches!(
        name,
        "current_instance"
            | "current_node"
            | "current_scope"
            | "enter_call"
            | "exit_call"
            | "enter_component"
            | "exit_component"
            | "enter_slot"
            | "exit_slot"
            | "start_group"
            | "end_group"
            | "set_current_instance"
    )
}

pub(crate) fn runtime_api_label(api: CompostRuntimeApi) -> &'static str {
    match api {
        CompostRuntimeApi::EntryPointNew => "EntryPoint::new",
        CompostRuntimeApi::Remember => "remember",
        CompostRuntimeApi::RememberWithKey => "remember_with_key",
        CompostRuntimeApi::Retain => "retain",
        CompostRuntimeApi::RetainWithKey => "retain_with_key",
        CompostRuntimeApi::ProvideContext => "provide_context",
        CompostRuntimeApi::UseContext => "use_context",
        CompostRuntimeApi::Launch => "launch",
        CompostRuntimeApi::LaunchOnce => "launch_once",
        CompostRuntimeApi::UseRouter => "use_router",
        CompostRuntimeApi::Key => "key",
        CompostRuntimeApi::Layout => "layout",
        CompostRuntimeApi::Group => "group",
        CompostRuntimeApi::Popup => "popup",
        CompostRuntimeApi::Animation => "animation",
        CompostRuntimeApi::CallbackNew => "Callback::new",
        CompostRuntimeApi::CallbackWithNew => "CallbackWith::new",
        CompostRuntimeApi::RenderSlotNew => "RenderSlot::new",
        CompostRuntimeApi::RenderSlotWithNew => "RenderSlotWith::new",
        CompostRuntimeApi::RenderSlotRender => "RenderSlot::render",
        CompostRuntimeApi::RenderSlotWithRender => "RenderSlotWith::render",
        CompostRuntimeApi::InternalRuntime => "internal runtime API",
    }
}

pub(crate) fn compost_crates(db: &RootDatabase) -> HashSet<Crate> {
    all_crates(db)
        .iter()
        .copied()
        .filter(|krate| crate_has_compost_name(db, *krate))
        .collect()
}

pub(crate) fn crate_has_compost_name(db: &RootDatabase, krate: Crate) -> bool {
    krate
        .extra_data(db)
        .display_name
        .as_ref()
        .is_some_and(|name| {
            matches!(
                name.crate_name().as_str(),
                "compost_build"
                    | "compost_components"
                    | "compost_foundation"
                    | "compost_macros"
                    | "compost_mobile"
                    | "compost_platform"
                    | "compost_shard"
                    | "compost_ui"
            )
        })
}
