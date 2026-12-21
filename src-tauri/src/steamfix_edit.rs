//! The two Steam Desktop Layout fixes, applied to a parsed layout file
//! (`controller_mappings`). No file or Steam access here, so it can be tested
//! anywhere; `win::steamfix` does the files and the Steam restart.
//!
//! 1. Right stick to None: every action set's "right_joystick active" source
//!    binding becomes "inactive", which is how Steam stores a source with no
//!    mode. The group itself is kept, so Undo isn't needed to get it back in
//!    Steam's editor.
//! 2. No action-set switch on a long press of Start or Back: the Long_Press
//!    activators on `button_menu` and `button_escape` that change the action
//!    set (CHANGE_PRESET) are removed. That is what pops up "Action Set
//!    Activated" while the menu combo is held.

use crate::vdf::Value;

/// What a fix pass changed.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub right_stick: usize,
    pub long_press: usize,
}

impl Changes {
    pub fn any(&self) -> bool {
        self.right_stick + self.long_press > 0
    }
}

/// Apply both fixes to a parsed layout file. Errors when it isn't a layout.
pub fn apply(file: &mut Value) -> Result<Changes, String> {
    let root = file.get_mut("controller_mappings").ok_or("Not a Steam Input layout")?;
    let pairs = root.block_mut().ok_or("Not a Steam Input layout")?;
    let mut ch = Changes::default();
    for (key, v) in pairs.iter_mut() {
        if key.eq_ignore_ascii_case("preset") {
            ch.right_stick += right_stick_off(v);
        } else if key.eq_ignore_ascii_case("group") {
            ch.long_press += drop_long_press(v);
        }
    }
    Ok(ch)
}

/// True when both fixes are already in (nothing left to change).
#[cfg(test)]
pub fn is_applied(file: &Value) -> bool {
    let mut copy = file.clone();
    matches!(apply(&mut copy), Ok(c) if !c.any())
}

fn right_stick_off(preset: &mut Value) -> usize {
    let Some(b) = preset.get_mut("group_source_bindings").and_then(Value::block_mut) else { return 0 };
    let mut n = 0;
    for (_, v) in b.iter_mut() {
        if let Value::Str(s) = v {
            let mut parts = s.split_whitespace();
            if parts.next() == Some("right_joystick") && parts.next() == Some("active") {
                let rest: Vec<&str> = parts.collect();
                *s = std::iter::once("right_joystick").chain(std::iter::once("inactive")).chain(rest).collect::<Vec<_>>().join(" ");
                n += 1;
            }
        }
    }
    n
}

fn drop_long_press(group: &mut Value) -> usize {
    let Some(inputs) = group.get_mut("inputs").and_then(Value::block_mut) else { return 0 };
    let mut n = 0;
    for (name, input) in inputs.iter_mut() {
        let lower = name.to_ascii_lowercase();
        if lower != "button_menu" && lower != "button_escape" {
            continue;
        }
        let Some(acts) = input.get_mut("activators").and_then(Value::block_mut) else { continue };
        let before = acts.len();
        acts.retain(|(k, v)| !(k.eq_ignore_ascii_case("Long_Press") && changes_action_set(v)));
        n += before - acts.len();
    }
    n
}

fn changes_action_set(activator: &Value) -> bool {
    let Some(b) = activator.get("bindings").and_then(Value::block) else { return false };
    b.iter().any(|(_, v)| v.str().is_some_and(|s| s.contains("CHANGE_PRESET") || s.contains("change_preset")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vdf;

    const SAMPLE: &str = r#""controller_mappings"
{
	"version"		"3"
	"controller_type"		"controller_triton"
	"group"
	{
		"id"		"7"
		"mode"		"switches"
		"inputs"
		{
			"button_menu"
			{
				"activators"
				{
					"Full_Press"
					{
						"bindings"
						{
							"binding"		"key_press TAB"
						}
					}
					"Long_Press"
					{
						"bindings"
						{
							"binding"		"controller_action CHANGE_PRESET 2 1 1"
						}
					}
				}
			}
			"button_a"
			{
				"activators"
				{
					"Long_Press"
					{
						"bindings"
						{
							"binding"		"controller_action CHANGE_PRESET 2 1 1"
						}
					}
				}
			}
		}
	}
	"preset"
	{
		"id"		"0"
		"group_source_bindings"
		{
			"8"		"right_joystick inactive"
			"25"		"right_joystick active"
			"9"		"dpad active"
		}
	}
}
"#;

    #[test]
    fn fixes_and_is_idempotent() {
        let mut v = vdf::parse(SAMPLE).unwrap();
        assert!(!is_applied(&v));
        let ch = apply(&mut v).unwrap();
        assert_eq!(ch, Changes { right_stick: 1, long_press: 1 });
        let out = vdf::write(&v);
        assert!(out.contains("\"25\"\t\t\"right_joystick inactive\""));
        assert!(out.contains("key_press TAB"));
        // Only Start's and Back's long press go; button_a keeps its own.
        assert_eq!(out.matches("Long_Press").count(), 1);
        assert!(is_applied(&v));
        assert!(!apply(&mut v).unwrap().any());
    }

    #[test]
    fn refuses_other_files() {
        let mut v = vdf::parse("\"controller_config\"\n{\n}\n").unwrap();
        assert!(apply(&mut v).is_err());
    }
}
