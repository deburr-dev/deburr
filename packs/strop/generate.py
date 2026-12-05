"""Offline: python3 packs/strop/generate.py /path/to/strop.git > packs/strop/pack.toml

Read committed objects, not the upstream worktree. On refresh review serde attributes,
Config::parse/validated and Cargo.lock; recheck the alternate serde representations
with the released binary before moving the pin. Not part of a build or check.
"""

import json
import re
import subprocess
import sys
import tomllib

REV = "06e7dc0da03cf2ebf687d443f40d43910954c07b"
CONFIG = "crates/strop-engine/src/config.rs"
THEME = "crates/strop-core/src/theme.rs"


def blob(path):
    return subprocess.check_output(
        ["git", "-C", sys.argv[1], "show", f"{REV}:{path}"], encoding="utf-8"
    )


def body(source, declaration):
    return source.split(declaration + " {\n", 1)[1].split("\n}", 1)[0].splitlines()


def fields(source, name):
    declaration = "pub struct " + name
    if '#[serde(default, deny_unknown_fields)]\n' + declaration not in source:
        raise ValueError(f"review deserialization of {name}")
    for line in body(source, declaration):
        line = line.strip()
        if line.startswith("///"):
            continue
        # Only Config::provenance, skipped in both directions at this pin.
        if line in ("#[serde(skip)]", "pub(crate) provenance: Provenance,") and name == "Config":
            continue
        match = re.fullmatch(r"pub (\w+): (.+),", line)
        if not match:
            raise ValueError(f"unhandled {name} declaration: {line}")
        yield match.groups()


def inline(value):
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{k} = {inline(v)}" for k, v in value.items()) + " }"
    if isinstance(value, list):
        return "[" + ", ".join(map(inline, value)) + "]"
    return json.dumps(value)


def enum(source, path, name, rename):
    declaration = "pub enum " + name
    if f'#[serde(rename_all = "{rename}")]\n{declaration}' not in source:
        raise ValueError(f"review spelling of {name}")
    variants = []
    for line in body(source, declaration):
        if line.strip() == "#[default]":
            continue
        variant = re.fullmatch(r"    ([A-Z][A-Za-z]*),", line)
        if not variant:
            raise ValueError(f"unknown variant syntax: {line}")
        word = variant[1]
        if rename == "kebab-case":
            word = re.sub(r"(?<!^)([A-Z])", r"-\1", word)
        variants.append(word.lower())
    # serde/TOML also accepts a unit variant tagged with an empty table or
    # array. Format 1 can't require one key or an empty array.
    tag = {"any": ["table", "[free]"]}
    src = f"s:{path}#{name}"
    return {"src": src, "any": [{"enum": variants}, {"src": src, "key": dict.fromkeys(variants, tag)}]}


def generate():
    config = blob(CONFIG)
    release = tomllib.loads(blob("Cargo.toml"))["workspace"]["package"]["version"]
    bounds = [int(re.search(rf"pub const TAB_SIZE_{side}: usize = (\d+);", config)[1]) for side in ("MIN", "MAX")]
    types = {
        "bool": "bool",
        "IndentStyle": enum(config, CONFIG, "IndentStyle", "lowercase"),
        "strop_core::theme::ThemeId": enum(blob(THEME), THEME, "ThemeId", "kebab-case"),
    }

    def table(name):
        keys = {}
        for field, rust in fields(config, name):
            if rust.startswith("Option<") and rust.endswith(">"):
                rust = rust[7:-1]
            if (field, rust) == ("tab_size", "usize"):
                keys[field] = {"type": "int", "min": bounds[0], "max": bounds[1]}
            else:
                keys[field] = types[rust]
        return {"src": f"s:{CONFIG}#{name}", "key": keys}

    for struct in ("CompletionSettings", "LanguageIndent"):
        schema = table(struct)
        # serde struct deserialization also accepts positional sequences. There
        # is no tuple/length constraint in format 1: check common item kinds.
        items = list(schema["key"].values())
        item = items[0] if all(v == items[0] for v in items) else {"any": items}
        types[struct] = {"any": [schema, {"item": item}]}
    types["std::collections::BTreeMap<String, LanguageIndent>"] = {
        "src": f"s:{CONFIG}#Config", "each": types["LanguageIndent"]
    }
    root = table("Config")
    print(f'''# Generated from strop v{release}; see generate.py and oracle.toml.
pack = 1
id = "strop"
revision = 1
engine_min = "0.1.0"

[tool]
upstream = "github:stropdev/strop"
versioning = "semver"
on-unknown = "warns"

[coverage]
verified = ["{release}", "{release}"]
evidence = "derived"

[source.s]
kind = "source"
rev = "{REV}"
watch = {inline([CONFIG, THEME, 'Cargo.toml', 'Cargo.lock'])}

[file.config]
format = "toml"
match = ["{{config}}/strop/config.toml"]

[file.config.root]
src = "{root['src']}"''')
    for key, schema in root["key"].items():
        print(f"key.{key} = {inline(schema)}")


if __name__ == "__main__":
    generate()
