use super::*;
#[test]
fn local_only_compatibility() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("temp.json");
    let (books, group) = parse_backup(
        json!({"version":1,"comics":[{"id":1,"name":"甲","author":"作者"},{"id":2,"name":"乙","author":""},{"id":1,"name":"重复","author":""}]}),
    )?;
    assert!(!group);
    assert_eq!(
        edit(
            &file,
            Action::Merge {
                comics: books.clone()
            }
        )?,
        2
    );
    assert_eq!(
        edit(
            &file,
            Action::Merge {
                comics: books.clone()
            }
        )?,
        0
    );
    edit(
        &file,
        Action::Add {
            book: books[1].clone(),
        },
    )?;
    assert_eq!(
        read_library(&file)?.comics,
        vec![books[1].clone(), books[0].clone()]
    );
    let group = group_backup(read_library(&file)?);
    let (round_trip, group) = parse_backup(group)?;
    assert!(group);
    assert_eq!(round_trip, read_library(&file)?.comics);
    let previous = fs::read(&file)?;
    for bad in [
        json!({"version":1,"accounts":{},"comics":[]}),
        json!({"version":2,"comics":[]}),
        json!({"version":1,"comics":{},"groups":[]}),
    ] {
        assert!(parse_backup(bad).is_err());
    }
    assert!(edit(
        &file,
        Action::Merge {
            comics: vec![Book {
                id: 0,
                name: "".into(),
                author: "".into()
            }]
        }
    )
    .is_err());
    assert_eq!(fs::read(&file)?, previous);
    assert_eq!(edit(&file, Action::Remove { ids: vec![2, 1, 1] })?, 2);
    assert!(read_library(&file)?.comics.is_empty());
    fs::write(&file, b"broken")?;
    assert!(edit(&file, Action::Merge { comics: books }).is_err());
    assert_eq!(fs::read(&file)?, b"broken");
    Ok(())
}
