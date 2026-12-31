// Run against both the immutable 0.6 source and the new trial on the private
// runner. The disposable archive is outside the artifact directory.
use anyhow::Result;
use mustamsakati::{
    backup, enhance,
    library::{original, Library},
};
use std::{env, fs, path::PathBuf};

#[test]
fn encrypted_archive_from_paper_trial() -> Result<()> {
    let Some(work) = env::var_os("TRANSFER_FIXTURE") else {
        return Ok(());
    };
    let work = PathBuf::from(work);
    let writer = env::var_os("WRITE_06").is_some();
    let root = work.join(if writer { "old" } else { "new" });
    fs::create_dir_all(&root)?;
    let archive = work.join("paper-trial.msr");
    let mut lib = Library::load(&root)?;
    let photo = root.join("input.png");
    let password = "sample-only-migration";
    let pages = [
        include_bytes!("../assets/sheet1.png").as_slice(),
        include_bytes!("../assets/sheet0.png").as_slice(),
    ];
    let card = include_bytes!("../assets/00.jpg");
    if writer {
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.6.0");
        let id = lib.create(8);
        for bytes in pages {
            fs::write(&photo, bytes)?;
            lib.add(&root, id, &photo)?;
        }
        let doc = lib.edit(id)?;
        doc.name = "عقد تجريبي".into();
        doc.pages[0].angle = 1;
        doc.pages[1].masks.push([0.11, 0.11, 0.2, 0.2]);
        doc.pages[1].adjust = enhance::PRESETS[2].1;
        let id = lib.create(0);
        fs::write(&photo, card)?;
        lib.add(&root, id, &photo)?;
        backup::save(&root, &lib, &archive, password)?;
        println!("Wrote encrypted 0.6 fixture with two documents");
    } else {
        let id = lib.create(8);
        fs::write(&photo, pages[0])?;
        lib.add(&root, id, &photo)?;
        let original_doc = lib.doc(id)?.clone();
        backup::restore(&root, &mut lib, &archive, password)?;
        let reloaded = Library::load(&root)?;
        assert_eq!(reloaded.docs.len(), 3);
        assert_eq!(reloaded.doc(id)?, &original_doc);
        let restored = &reloaded.docs[1];
        assert_eq!(restored.name, "عقد تجريبي");
        assert_eq!(restored.pages.len(), 2);
        for (page, bytes) in restored.pages.iter().zip(pages) {
            assert_eq!(fs::read(original(&root, page.id))?, bytes);
        }
        assert_eq!(restored.pages[0].angle, 1);
        assert_eq!(restored.pages[1].masks, vec![[0.11, 0.11, 0.2, 0.2]]);
        assert_eq!(restored.pages[1].adjust, enhance::PRESETS[2].1);
        let card_page = &reloaded.docs[2].pages[0];
        assert_eq!(
            fs::read(original(&root, card_page.id))?.as_slice(),
            card.as_slice()
        );
        println!("Migrated 0.6 to {} with intact originals, order, rotation, masks, filter and existing library",env!("CARGO_PKG_VERSION"));
    }
    Ok(())
}
