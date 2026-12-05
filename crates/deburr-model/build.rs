use std::{env, error::Error, fmt::Write as _, fs, path::PathBuf};

use deburr_syntax::{Format, Kind, Seg, Tree};

fn field<'a>(tree: &'a Tree, code: &str, key: &str) -> Result<&'a str, Box<dyn Error>> {
    match tree
        .get(&[Seg::Key(code), Seg::Key(key)])
        .and_then(|id| tree.node(id))
        .map(|node| &node.kind)
    {
        Some(Kind::Str(text)) => Ok(text),
        _ => Err(format!("missing {code}.{key} in rules.toml").into()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let input = "../../rules.toml";
    println!("cargo:rerun-if-changed={input}");
    let (tree, errors) = deburr_syntax::parse(Format::Toml, &fs::read_to_string(input)?);
    if !errors.is_empty() {
        return Err("invalid rule catalogue TOML".into());
    }
    let mut variants = String::new();
    let mut arms = String::new();
    let mut ranks = String::new();
    let mut records = String::new();
    for id in tree.children(tree.root) {
        let entry = tree
            .node(*id)
            .and_then(|node| node.entry.as_ref())
            .ok_or("invalid rule entry")?;
        let code = entry.key.as_str();
        let [family, digits @ ..] = code.as_bytes() else {
            return Err("empty rule code".into());
        };
        if !family.is_ascii_uppercase()
            || digits.len() != 3
            || !digits.iter().all(u8::is_ascii_digit)
        {
            return Err(format!("invalid rule code {code}").into());
        }
        let rank = u32::from_be_bytes(code.as_bytes().try_into()?);
        let slug = field(&tree, code, "slug")?;
        let description = field(&tree, code, "description")?;
        writeln!(variants, "{code} = {rank},")?;
        writeln!(arms, "Self::{code} => &{code},")?;
        writeln!(ranks, "Self::{code} => {rank},")?;
        writeln!(
            records,
            "static {code}: Rule = Rule {{ code: Code::{code}, printed: \"DBR-{code}\", slug: {slug:?}, description: {description:?} }};"
        )?;
    }
    let catalogue = format!(
        "#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)] #[repr(u32)] pub enum Code {{ {variants} }}\nimpl Code {{ pub fn rule(self) -> &'static Rule {{ match self {{ {arms} }} }} pub const fn rank(self) -> u32 {{ match self {{ {ranks} }} }} }}\n{records}\npub static RULES: &[&Rule] = &[{}];",
        tree.children(tree.root)
            .iter()
            .filter_map(|id| tree.node(*id)?.entry.as_ref())
            .map(|entry| format!("&{}", entry.key.as_str()))
            .collect::<Vec<_>>()
            .join(",")
    );
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?).join("rules.rs"),
        catalogue,
    )?;
    Ok(())
}
