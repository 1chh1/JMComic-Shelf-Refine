use super::*;
fn prepare(dir: &Path) -> Result<()> {
    for name in ["images", "thumbs"] {
        fs::create_dir_all(dir.join(name))?;
    }
    Ok(())
}
#[test]
fn page_identity_crop_and_merge() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dir = dir.path();
    prepare(dir)?;
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(40, 60).write_to(&mut bytes, ImageFormat::Png)?;
    let source = Origin {
        comic_id: 100,
        comic_title: "测试".into(),
        chapter_id: 0,
        chapter_title: "第一章".into(),
        chapter_index: 0,
        page_index: 0,
    };
    for owner in ["1", "2"] {
        insert(
            dir,
            read_gallery(dir)?,
            source.clone(),
            bytes.get_ref(),
            None,
            Some(owner.to_owned()),
        )?;
    }
    let index = read_gallery(dir)?;
    assert_eq!(index.items.len(), 1);
    let first = index.items[0].clone();
    assert_eq!(first.owners, ["1", "2"]);
    assert_eq!(fs::read(image_path(dir, &first))?, *bytes.get_ref());
    assert!(crop(dir, index, &first.id, u32::MAX, 1, 5, 5, None).is_err());
    crop(dir, read_gallery(dir)?, &first.id, 2, 2, 11, 13, None)?;
    let cropped = read_gallery(dir)?.items[0].clone();
    assert_eq!((cropped.width, cropped.height), (11, 13));
    assert_eq!(fs::read(image_path(dir, &first))?, *bytes.get_ref());
    insert(
        dir,
        read_gallery(dir)?,
        Origin {
            chapter_index: 1,
            ..source
        },
        bytes.get_ref(),
        None,
        None,
    )?;
    assert_eq!(read_gallery(dir)?.items.len(), 3);
    let zip = dir.join("test.zip");
    write_zip(dir, &mut File::create(&zip)?)?;
    let other = dir.join("other");
    prepare(&other)?;
    assert_eq!(from_zip(&other, File::open(&zip)?)?["added"], 3);
    assert_eq!(from_zip(&other, File::open(&zip)?)?["added"], 0);
    assert_eq!(from_folder(&other, dir)?["added"], 0);
    let broken = dir.join("broken");
    prepare(&broken)?;
    let mut items = read_gallery(dir)?;
    items.items[1].id = "../bad".to_string();
    assert!(merge(&broken, items, |_| Ok(bytes.get_ref().clone())).is_err());
    assert!(read_gallery(&broken)?.items.is_empty());
    assert_eq!(fs::read_dir(broken.join("images"))?.count(), 0);
    let raw = json!({"version":1,"items":[{"id":Uuid::new_v4().to_string(),"galleryId":"default","comicId":123,"comicTitle":"test","chapterId":99,"chapterTitle":"ch","pageIndex":0,"width":40,"height":60,"createdAt":42}]});
    assert_eq!(
        merge(&other, serde_json::from_value(raw)?, |_| Ok(bytes
            .get_ref()
            .clone()))?["added"],
        1
    );
    Ok(())
}
