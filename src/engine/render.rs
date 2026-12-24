use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use minijinja::value::Serde;
use minijinja::{Environment, Value, context};

use super::config::Target;
use super::error::Error;
use super::output;
use super::palette::Palettes;

/// A template and the file it renders to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub template: PathBuf,
    pub output: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Rendered {
    pub output: PathBuf,
    pub text: String,
}

/// Expands the targets into jobs, each glob in path order. Two jobs with one output are an error.
pub fn jobs(targets: &[Target]) -> Result<Vec<Job>, Error> {
    let mut jobs = Vec::new();
    for target in targets {
        match target {
            Target::File { template, output } => jobs.push(Job {
                template: template.clone(),
                output: output.clone(),
            }),
            Target::Glob {
                pattern,
                output_dir,
            } => jobs.extend(glob_jobs(pattern, output_dir)?),
        }
    }
    let mut outputs = HashSet::new();
    if let Some(job) = jobs.iter().find(|job| !outputs.insert(&job.output)) {
        return Err(Error::DuplicateOutput {
            path: job.output.clone(),
        });
    }
    Ok(jobs)
}

/// The template context: the palette's `name`, its resolved `palette`, and every resolved
/// palette by name as `palettes`.
pub fn context(name: &str, palettes: &Palettes) -> Result<Value, Error> {
    Ok(context! {
        name => name,
        palette => Value::from(Serde(palettes.get(name)?)),
        palettes => Value::from(Serde(palettes.resolved())),
    })
}

/// Renders every job before returning, so that one failure leaves every output unwritten.
pub fn render(
    environment: &Environment<'_>,
    jobs: &[Job],
    context: &Value,
) -> Result<Vec<Rendered>, Error> {
    jobs.iter()
        .map(|job| {
            let source = fs::read_to_string(&job.template).map_err(|source| Error::Read {
                path: job.template.clone(),
                source,
            })?;
            let text = environment
                .render_named_str(&job.template.to_string_lossy(), &source, context.clone())
                .map_err(|source| Error::Render {
                    path: job.template.clone(),
                    source,
                })?;
            Ok(Rendered {
                output: job.output.clone(),
                text,
            })
        })
        .collect()
}

/// Checks every destination before writing any output.
pub fn write(rendered: &[Rendered], home: &Path, follow_symlinks: bool) -> Result<(), Error> {
    let destinations: Vec<PathBuf> = rendered
        .iter()
        .map(|file| output::destination(&file.output, home, follow_symlinks))
        .collect::<Result<_, _>>()?;
    for (file, destination) in rendered.iter().zip(destinations) {
        output::write_atomic(&destination, file.text.as_bytes())?;
    }
    Ok(())
}

fn glob_jobs(pattern: &Path, output_dir: &Path) -> Result<Vec<Job>, Error> {
    let text = pattern.to_str().ok_or_else(|| Error::NonUtf8Path {
        path: pattern.to_path_buf(),
    })?;
    let mut jobs = Vec::new();
    for entry in glob::glob(text).map_err(|source| Error::InvalidGlob {
        pattern: text.to_owned(),
        source,
    })? {
        let template = entry.map_err(|error| Error::Read {
            path: error.path().to_path_buf(),
            source: error.into(),
        })?;
        if let (true, Some(stem)) = (template.is_file(), template.file_stem()) {
            jobs.push(Job {
                output: output_dir.join(stem),
                template,
            });
        }
    }
    if jobs.is_empty() {
        return Err(Error::EmptyGlob {
            pattern: text.to_owned(),
        });
    }
    Ok(jobs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::config::Syntax;
    use crate::engine::template;

    #[test]
    fn jobs_expand_globs_in_path_order_and_strip_the_last_extension() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.conf.j2", "a.j2", "c.txt"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        fs::create_dir(dir.path().join("d.j2")).unwrap();
        let targets = [
            Target::File {
                template: "/t/one".into(),
                output: "/o/one".into(),
            },
            Target::Glob {
                pattern: dir.path().join("*.j2"),
                output_dir: "/out".into(),
            },
        ];
        let expected = [
            Job {
                template: "/t/one".into(),
                output: "/o/one".into(),
            },
            Job {
                template: dir.path().join("a.j2"),
                output: "/out/a".into(),
            },
            Job {
                template: dir.path().join("b.conf.j2"),
                output: "/out/b.conf".into(),
            },
        ];
        assert_eq!(jobs(&targets).unwrap(), expected);
    }

    #[test]
    fn jobs_reject_empty_globs_invalid_patterns_and_duplicate_outputs() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.j2"), "").unwrap();
        let glob = |pattern: &str| Target::Glob {
            pattern: dir.path().join(pattern),
            output_dir: "/out".into(),
        };
        assert!(matches!(
            jobs(&[glob("*.none")]),
            Err(Error::EmptyGlob { .. })
        ));
        assert!(matches!(jobs(&[glob("[")]), Err(Error::InvalidGlob { .. })));
        let file = Target::File {
            template: "/t".into(),
            output: "/out/a".into(),
        };
        assert!(matches!(
            jobs(&[glob("*.j2"), file]),
            Err(Error::DuplicateOutput { .. })
        ));
    }

    #[test]
    fn render_fails_whole_when_any_template_fails() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("good"), "{{ name }}").unwrap();
        fs::write(dir.path().join("bad"), "{{ missing }}").unwrap();
        let job = |name: &str| Job {
            template: dir.path().join(name),
            output: dir.path().join(format!("{name}.out")),
        };
        let environment = template::environment(&Syntax::default()).unwrap();
        let context = context! { name => "n" };
        assert_eq!(
            render(&environment, &[job("good")], &context).unwrap(),
            [Rendered {
                output: dir.path().join("good.out"),
                text: "n".into()
            }]
        );
        assert!(matches!(
            render(&environment, &[job("good"), job("bad")], &context),
            Err(Error::Render { .. })
        ));
        assert!(matches!(
            render(&environment, &[job("absent")], &context),
            Err(Error::Read { .. })
        ));
    }

    #[test]
    fn write_writes_nothing_when_any_destination_is_refused() {
        let home = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(home.path(), home.path().join("link")).unwrap();
        let rendered = [
            Rendered {
                output: home.path().join("ok"),
                text: "x".into(),
            },
            Rendered {
                output: home.path().join("link/no"),
                text: "y".into(),
            },
        ];
        assert!(matches!(
            write(&rendered, home.path(), false),
            Err(Error::SymlinkedOutput { .. })
        ));
        assert!(!home.path().join("ok").exists());
        write(&rendered[..1], home.path(), false).unwrap();
        assert_eq!(fs::read_to_string(home.path().join("ok")).unwrap(), "x");
    }
}
