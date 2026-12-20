---
enabled: true
active_analysis: true
languages: [rust, javascript]
thresholds:
  file_loc: 400
  function_loc: 50
  complexity: 15
---

# Code standards for Steamed Potato

Settings for the better-code `code-standards` plugin (standard level).
Rust files may run to the plugin's Rust limits (600 soft, 800 hard LOC).
A Rust `match` that only maps names to actions counts each arm as a branch,
so read high complexity on dispatch functions with that in mind.

Run `/code-standards:check src-tauri/src` or `/code-standards:check ui`.
