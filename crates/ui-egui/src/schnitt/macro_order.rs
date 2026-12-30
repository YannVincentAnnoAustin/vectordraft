//! The basic blocks of a folder in order: the subfolders are groups, and files called
//! “Block – Shape” are the shapes of one block. And the file of measures that goes with a block by
//! its name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::macro_window::Offered;

/// What stands between the name of a block and that of its shape.
const DASHES: [&str; 2] = [" – ", " - "];
/// The shape a block starts with, when it has it.
const STANDARD: &str = "Standard";
/// Folders for what is out of use.
const PUT_AWAY: [&str; 2] = ["alt", "archiv"];

/// Is `name` that of a folder for files out of use?
pub(super) fn is_put_away(name: &str) -> bool {
    PUT_AWAY.contains(&name.trim().to_lowercase().as_str())
}

/// One file of a block.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shape {
    /// Empty when the block has only this one.
    pub(crate) name: String,
    pub(crate) path: PathBuf,
}

/// A basic block, in one shape or several.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    /// The subfolder it is in, right below the folder of the blocks.
    pub(crate) group: Option<String>,
    /// Its name.
    name: String,
    /// Its name as it is listed: with the file behind it where the group has another one of that name.
    pub(crate) label: String,
    /// The one it starts with comes first.
    pub(crate) shapes: Vec<Shape>,
}

impl Block {
    /// The file it starts with.
    pub(crate) fn start(&self) -> Option<&Path> {
        self.shapes.first().map(|s| s.path.as_path())
    }

    pub(super) fn has(&self, path: &Path) -> bool {
        self.shapes.iter().any(|s| s.path == path)
    }

    /// Its name with the group before it: “Damen: Jacke”.
    pub(super) fn full_label(&self) -> String {
        match &self.group {
            Some(group) => format!("{group}: {}", self.label),
            None => self.label.clone(),
        }
    }
}

/// The block and the shape that `name` says.
fn divided(name: &str) -> Option<(&str, &str)> {
    let at = DASHES.iter().filter_map(|d| Some((name.find(d)?, d.len()))).min()?;
    let (block, shape) = (name.get(..at.0)?.trim(), name.get(at.0 + at.1..)?.trim());
    (!block.is_empty() && !shape.is_empty()).then_some((block, shape))
}

/// The folders between the folder of the blocks and the file `label`, which is its path from there.
fn folders(label: &str) -> Vec<String> {
    let mut all: Vec<String> = Path::new(label).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    all.pop();
    all
}

/// The blocks that the files make, each with the name it has: those of the folder itself first, then
/// the groups.
pub(super) fn blocks(files: Vec<(Offered, String)>) -> Vec<Block> {
    let folder = |o: &Offered| o.path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut shapes: BTreeMap<(PathBuf, String), usize> = BTreeMap::new();
    for (file, name) in &files {
        if let Some((block, _)) = divided(name) {
            *shapes.entry((folder(file), block.to_owned())).or_default() += 1;
        }
    }
    let several = |file: &Offered, block: &str| shapes.get(&(folder(file), block.to_owned())).is_some_and(|n| *n > 1);
    // Each with where it is in its group: the file, or the folder of the shapes.
    let mut out: Vec<(Block, String)> = vec![];
    let mut found: BTreeMap<(PathBuf, String), usize> = BTreeMap::new();
    for (file, name) in files {
        let within = folders(&file.label);
        let shape = match divided(&name).filter(|(block, _)| several(&file, block)) {
            Some((block, shape)) => Some((block.to_owned(), shape.to_owned())),
            // The block without a shape in its name, beside those that have one.
            None => several(&file, &name).then(|| (name.clone(), STANDARD.to_owned())),
        };
        let from_group = |label: &str| Path::new(label).components().skip(1.min(within.len())).collect::<PathBuf>().to_string_lossy().into_owned();
        let Some((block, shape)) = shape else {
            let shapes = vec![Shape { name: String::new(), path: file.path }];
            out.push((Block { group: within.first().cloned(), label: name.clone(), name, shapes }, from_group(&file.label)));
            continue;
        };
        let key = (folder(&file), block.clone());
        let shape = Shape { name: shape, path: file.path };
        if let Some((block, _)) = found.get(&key).and_then(|i| out.get_mut(*i)) {
            block.shapes.push(shape);
        } else {
            found.insert(key, out.len());
            let place = from_group(&within.join("/"));
            out.push((Block { group: within.first().cloned(), label: block.clone(), name: block, shapes: vec![shape] }, place));
        }
    }
    for (block, _) in &mut out {
        block.shapes.sort_by_cached_key(|s| (folded(&s.name) != folded(STANDARD), s.name.to_lowercase(), s.path.clone()));
        let twice: Vec<bool> = block.shapes.iter().map(|s| block.shapes.iter().filter(|o| o.name == s.name).count() > 1).collect();
        for (shape, _) in block.shapes.iter_mut().zip(twice).filter(|(_, twice)| *twice) {
            let file = shape.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            shape.name = format!("{}  ({file})", shape.name);
        }
    }
    out.sort_by_cached_key(|(b, place)| (b.group.as_ref().map(|g| g.to_lowercase()), b.name.to_lowercase(), place.to_lowercase()));
    let same = |a: &Block, b: &Block| a.group == b.group && a.name == b.name;
    let twice: Vec<bool> = out.iter().map(|(b, place)| !place.is_empty() && out.iter().filter(|(o, _)| same(o, b)).count() > 1).collect();
    let told = |((mut block, place), twice): ((Block, String), bool)| {
        if twice {
            block.label = format!("{}  ({place})", block.name);
        }
        block
    };
    out.into_iter().zip(twice).map(told).collect()
}

/// `name` for comparing: letters and digits alone, small ones, “Ä” as “ae”.
fn folded(name: &str) -> String {
    name.chars().map(folded_letter).collect()
}

fn folded_letter(c: char) -> String {
    match c {
        'ä' | 'Ä' => "ae".into(),
        'ö' | 'Ö' => "oe".into(),
        'ü' | 'Ü' => "ue".into(),
        'ß' => "ss".into(),
        // The two dots on their own, as files from a Mac have them.
        '\u{308}' => "e".into(),
        c => crate::i18n::name_sort_key(&c.to_string()).chars().filter(|c| c.is_alphanumeric()).collect(),
    }
}

/// What follows `name` in `text` when it begins with it as whole words: “_Gr50” in “Sakko_Gr50”, and
/// nothing for “Westernhemd” and “Weste”.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let want = folded(name);
    let (mut got, mut before) = (String::new(), ' ');
    for (at, c) in text.char_indices() {
        let mark = ('\u{300}'..='\u{36f}').contains(&c);
        if got.len() >= want.len() && !mark {
            let ends = !c.is_alphabetic() || before.is_lowercase() && c.is_uppercase();
            return text.get(at..).filter(|_| ends && got == want && !want.is_empty());
        }
        got += &folded_letter(c);
        before = c;
    }
    (got == want && !want.is_empty()).then_some("")
}

/// A file of measures that goes with a block by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fitting {
    pub(super) path: PathBuf,
    /// It is for this shape of the block, not for the block in general.
    pub(super) for_shape: bool,
}

/// The file among `tables` whose name begins with that of the block in the file `path`, best with its
/// shape, too. One in a folder that is called like the block's group goes first, and one in a folder
/// of another group is not for it.
pub(super) fn measures_for(path: &Path, blocks: &[Block], tables: &[Offered]) -> Option<Fitting> {
    let block = blocks.iter().find(|b| b.has(path))?;
    let own = block.shapes.iter().find(|s| s.path == path)?;
    // A single file may have a shape in its name all the same.
    let (name, shape) = match divided(&block.name).filter(|_| block.shapes.len() == 1) {
        Some((name, shape)) => (name, shape),
        None => (block.name.as_str(), own.name.as_str()),
    };
    let group = block.group.as_deref().map(folded);
    let others: Vec<String> = blocks.iter().filter_map(|b| b.group.as_deref()).map(folded).filter(|g| Some(g) != group.as_ref()).collect();
    let fits = |table: &Offered| {
        let stem = table.path.file_stem()?.to_string_lossy().into_owned();
        let rest = after(&stem, name)?;
        // Not one for a block with a longer name, or for another shape.
        let longer = |b: &&Block| folded(&b.name).len() > folded(name).len() && b.name != block.name && after(&stem, &b.name).is_some();
        let folders = folders(&table.label);
        if blocks.iter().any(|b| longer(&b)) || folders.iter().any(|f| is_put_away(f)) {
            return None;
        }
        let of_shape = Some(shape).filter(|s| !s.is_empty()).and_then(|s| after(rest, s));
        let other_shape = |s: &&Shape| s.path != path && folded(&s.name) != folded(STANDARD) && after(rest, &s.name).is_some();
        if of_shape.is_none() && block.shapes.iter().any(|s| other_shape(&s)) {
            return None;
        }
        let folders: Vec<String> = folders.iter().map(|f| folded(f)).collect();
        let place = if folders.iter().any(|f| Some(f) == group.as_ref()) {
            0
        } else if !folders.iter().any(|f| others.contains(f)) {
            1
        } else if group.is_none() {
            2
        } else {
            return None;
        };
        let words = of_shape.unwrap_or(rest).chars().count();
        Some(((of_shape.is_none(), place, words, table.label.to_lowercase()), table.path.clone()))
    };
    let ((general, ..), path) = tables.iter().filter_map(fits).min()?;
    Some(Fitting { path, for_shape: !general })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(files: &[(&str, &str)]) -> Vec<Block> {
        blocks(files.iter().map(|(label, name)| (offered(label), (*name).to_owned())).collect())
    }

    fn offered(label: &str) -> Offered {
        Offered { path: Path::new("/blocks").join(label), label: label.to_owned() }
    }

    /// The names as the window lists them, each with its shapes.
    fn told(blocks: &[Block]) -> Vec<(String, Vec<&str>)> {
        blocks.iter().map(|b| (b.full_label(), b.shapes.iter().map(|s| s.name.as_str()).collect())).collect()
    }

    fn one(label: &str) -> (String, Vec<&'static str>) {
        (label.to_owned(), vec![""])
    }

    #[test]
    fn files_make_blocks_with_shapes_in_groups() {
        let all = listed(&[
            ("Damen/w1.sm2d", "Weste – klassisch"),
            ("Damen/w2.sm2d", "Weste – Standard"),
            ("Damen/mehr/m.sm2d", "Mantel – lose"),
            ("Herren/w.sm2d", "Weste - schmal"),
            ("Herren/w3.sm2d", "Weste - Bauch"),
            ("rock.sm2d", "Rock"),
            ("Herren/h.sm2d", "Hemd"),
        ]);
        let want = [
            one("Rock"),
            // One alone stays as it is, and what lies deeper belongs to the group.
            one("Damen: Mantel – lose"),
            ("Damen: Weste".into(), vec!["Standard", "klassisch"]),
            one("Herren: Hemd"),
            ("Herren: Weste".into(), vec!["Bauch", "schmal"]),
        ];
        assert_eq!(told(&all), want);
    }

    #[test]
    fn blocks_of_one_name_are_told_apart() {
        let all = listed(&[
            ("a.sm2d", "Rock"),
            ("b.sm2d", "Rock"),
            ("Damen/a.sm2d", "Rock"),
            ("Damen/x/1.sm2d", "Jacke – lose"),
            ("Damen/x/2.sm2d", "Jacke – eng"),
            ("Damen/x/3.sm2d", "Jacke"),
            ("Damen/y/1.sm2d", "Jacke – lose"),
            ("Damen/y/2.sm2d", "Jacke – lose"),
        ]);
        let want = [
            one("Rock  (a.sm2d)"),
            one("Rock  (b.sm2d)"),
            ("Damen: Jacke  (x)".into(), vec!["Standard", "eng", "lose"]),
            ("Damen: Jacke  (y)".into(), vec!["lose  (1.sm2d)", "lose  (2.sm2d)"]),
            one("Damen: Rock"),
        ];
        assert_eq!(told(&all), want);
    }

    #[test]
    fn the_file_of_measures_goes_by_block_shape_and_group() {
        let all = listed(&[
            ("Herren/1.sm2d", "Sakko – Standard"),
            ("Herren/2.sm2d", "Sakko – untersetzt"),
            ("Herren/3.sm2d", "Sakko – Bauch"),
            ("Herren/4.sm2d", "T-Shirt"),
            ("Herren/5.sm2d", "Weste – Standard"),
            ("Herren/6.sm2d", "Weste – starker Bauch"),
            ("Damen/5.sm2d", "Weste"),
            ("Damen/7.sm2d", "Hose"),
            ("Damen/8.sm2d", "Hose weit"),
            ("Damen/9.sm2d", "Ärmel"),
            ("Damen/10.sm2d", "Top"),
            ("Damen/11.sm2d", "Poncho – kurz"),
            ("frei.sm2d", "Weste"),
        ]);
        let tables: Vec<Offered> = [
            "Sakko_Bauch_Gr51.xlsx",
            "Sakko_Gr50.xlsx",
            "Sakko_untersetzt_Gr25.xlsx",
            "TShirt_Gr50.xlsx",
            "Westernhemd.xlsx",
            "Weste_Gr50.xlsx",
            "Alt/Weste_1.xlsx",
            "Damen/Weste_Bu94.xlsx",
            "Herren/Weste_starker_Bauch_Gr51.xlsx",
            "Hose_weit_Gr38.xlsx",
            "A\u{308}rmel_Gr38.xlsx",
            "Topas.xlsx",
            "Poncho_kurz_Gr40.xlsx",
        ]
        .map(offered)
        .into();
        for (file, want) in [
            ("Herren/1.sm2d", Some(("Sakko_Gr50.xlsx", false))),
            ("Herren/2.sm2d", Some(("Sakko_untersetzt_Gr25.xlsx", true))),
            ("Herren/3.sm2d", Some(("Sakko_Bauch_Gr51.xlsx", true))),
            ("Herren/4.sm2d", Some(("TShirt_Gr50.xlsx", false))),
            ("Herren/5.sm2d", Some(("Weste_Gr50.xlsx", false))),
            ("Herren/6.sm2d", Some(("Herren/Weste_starker_Bauch_Gr51.xlsx", true))),
            ("Damen/5.sm2d", Some(("Damen/Weste_Bu94.xlsx", false))),
            ("Damen/7.sm2d", None),
            ("Damen/8.sm2d", Some(("Hose_weit_Gr38.xlsx", false))),
            ("Damen/9.sm2d", Some(("A\u{308}rmel_Gr38.xlsx", false))),
            ("Damen/10.sm2d", None),
            ("Damen/11.sm2d", Some(("Poncho_kurz_Gr40.xlsx", true))),
            ("frei.sm2d", Some(("Weste_Gr50.xlsx", false))),
        ] {
            let got = measures_for(&offered(file).path, &all, &tables);
            assert_eq!(got, want.map(|(label, for_shape)| Fitting { path: offered(label).path, for_shape }), "{file}");
        }
        // Without one for the shape the one for the block does.
        let got = measures_for(&offered("Herren/2.sm2d").path, &all, &tables[..2]);
        assert_eq!(got.map(|f| f.path), Some(offered("Sakko_Gr50.xlsx").path));
    }
}
