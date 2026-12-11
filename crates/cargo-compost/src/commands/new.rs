use std::{fs, path::Path, time::Instant};

use anyhow::{Context, Result};
use handlebars::Handlebars;
use include_dir::{Dir, include_dir};
use inquire::Select as ChoicePrompt;
use serde_json::json;

use crate::{
    output,
    template::{dependency_versions, write_project_guidance, write_template_dir_at},
};

static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates");

pub fn execute(name: &str, template: &str, framework_path: Option<&Path>) -> Result<()> {
    let project_dir = Path::new(name);

    // Check if directory already exists
    if project_dir.exists() {
        anyhow::bail!("Directory '{}' already exists", name);
    }

    let dependencies = dependency_specs(framework_path)?;

    // Create project directory
    fs::create_dir_all(project_dir).context("Failed to create project directory")?;

    // Generate project from template
    let started = Instant::now();
    generate_from_template(project_dir, template, dependencies)?;

    let duration = output::format_duration(started.elapsed());
    output::status(
        "Created",
        format!(
            "compost app `{}` (template `{}`) in {}",
            name, template, duration
        ),
    );
    output::note("Next steps:");
    output::step(format!("cd {}", name));
    output::step("cargo compost-ui dev");

    Ok(())
}

/// Select template interactively if not specified
pub fn select_template_interactive() -> Result<String> {
    let templates: Vec<String> = TEMPLATES
        .dirs()
        .filter_map(|d| d.path().file_name()?.to_str().map(|s| s.to_string()))
        .filter(|name| name != "plugin")
        .collect();

    if templates.is_empty() {
        anyhow::bail!("No templates found");
    }

    if templates.len() == 1 {
        return Ok(templates[0].clone());
    }

    let selection = ChoicePrompt::new("Select a template", templates.clone())
        .with_help_message("Use arrow keys to navigate, Enter to confirm")
        .prompt()?;

    Ok(selection)
}

fn dependency_specs(framework_path: Option<&Path>) -> Result<serde_json::Value> {
    let versions = dependency_versions()?;
    let framework_path = framework_path.map(std::path::absolute).transpose()?;
    let mut dependencies = serde_json::Map::new();

    for (name, directory) in [
        ("compost_ui", "compost-ui"),
        ("compost_ui_components", "crates/compost-components"),
        ("compost_ui_foundation", "crates/compost-foundation"),
        ("compost_ui_build", "crates/compost-build"),
    ] {
        let version = versions[name]
            .as_str()
            .context("Missing scaffold version")?;
        let spec = if let Some(framework_path) = &framework_path {
            let path = framework_path.join(directory);
            anyhow::ensure!(
                path.join("Cargo.toml").is_file(),
                "Missing Compost crate manifest at {}",
                path.join("Cargo.toml").display()
            );
            let path = path
                .to_str()
                .context("Framework path must be valid UTF-8")?;
            format!("{{ path = {} }}", toml::Value::String(path.to_owned()))
        } else {
            toml::Value::String(version.to_owned()).to_string()
        };
        dependencies.insert(name.to_owned(), spec.into());
    }

    Ok(dependencies.into())
}

fn generate_from_template(
    project_dir: &Path,
    template: &str,
    dependencies: serde_json::Value,
) -> Result<()> {
    if template == "plugin" {
        anyhow::bail!("Template '{}' is reserved for plugins", template);
    }
    // Find template directory
    let template_dir = TEMPLATES
        .get_dir(template)
        .ok_or_else(|| anyhow::anyhow!("Template '{}' not found", template))?;

    let project_name = project_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("compost-app")
        .to_string();
    let project_name_snake = project_name.replace('-', "_");
    let lib_name = format!("{project_name_snake}_lib");

    let mut handlebars = Handlebars::new();
    handlebars.register_escape_fn(handlebars::no_escape);

    let data = json!({
        "dependencies": dependencies,
        "app_identifier": compost_build::application::AppConfig::load(project_dir, &project_name)?.identifier,
        "project_name": project_name,
        "project_name_snake": project_name_snake,
        "lib_name": lib_name,
    });

    write_template_dir_at(
        template_dir,
        project_dir,
        template_dir.path(),
        &handlebars,
        &data,
    )?;
    write_project_guidance(project_dir)
}
