use std::{fs, io::Cursor, path::Path, time::Duration};

use eyre::{ensure, eyre};
use image::{
    codecs::{png::PngDecoder, webp::WebPDecoder},
    ImageFormat, ImageReader,
};
use tauri::{ipc::Response, AppHandle, Manager};
use tokio::{process::Command, sync::Mutex, time::timeout};

const ENGINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/waifu2x.zip"));
const MODEL: &str = "models-upconv_7_anime_style_art_rgb";
const EXECUTABLE: &str = if cfg!(windows) {
    "waifu2x-ncnn-vulkan.exe"
} else {
    "waifu2x-ncnn-vulkan"
};
const MAX_SOURCE_BYTES: usize = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 4_000_000;
const MAX_DIMENSION: u32 = 8192;
const INFERENCE_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Default)]
pub struct UpscaleState(Mutex<Option<tempfile::TempDir>>);

#[tauri::command]
pub fn reader_upscale_available() -> bool {
    !ENGINE.is_empty()
}

#[tauri::command]
pub async fn upscale_reader_page(
    app: AppHandle,
    token: u32,
    index: usize,
) -> Result<Response, String> {
    upscale_page(&app, token, index)
        .await
        .map(Response::new)
        .map_err(|error| {
            tracing::debug!(%error, token, index, "阅读页超分失败");
            error.to_string()
        })
}

async fn upscale_page(app: &AppHandle, token: u32, index: usize) -> eyre::Result<Vec<u8>> {
    ensure!(reader_upscale_available(), "Waifu2x 引擎不可用");
    let state = app.state::<UpscaleState>();
    let mut state = state.0.lock().await;

    let page_app = app.clone();
    let (bytes, extension, width, height) = tauri::async_runtime::spawn_blocking(move || {
        let (bytes, _) = crate::reader::load_page(&page_app, token, index)
            .ok_or_else(|| eyre!("该章节已关闭"))??;
        let (extension, width, height) = image_info(&bytes)?;
        Ok::<_, eyre::Report>((bytes, extension, width, height))
    })
    .await??;

    if state.is_none() {
        let cache = app.path().app_cache_dir()?;
        *state = Some(tauri::async_runtime::spawn_blocking(move || extract_engine(&cache)).await??);
    }
    let engine = state
        .as_ref()
        .ok_or_else(|| eyre!("Waifu2x 引擎不可用"))?
        .path();
    let job = tempfile::tempdir_in(engine)?;
    let source = job.path().join(format!("page.{extension}"));
    let output = job.path().join("enhanced.png");
    tokio::fs::write(&source, bytes).await?;

    infer(engine, &source, &output).await?;

    let enhanced = tokio::fs::read(output).await?;
    let reader = ImageReader::with_format(Cursor::new(&enhanced), ImageFormat::Png);
    ensure!(
        reader.into_dimensions()? == (width * 2, height * 2),
        "超分结果尺寸无效"
    );
    Ok(enhanced)
}

fn image_info(bytes: &[u8]) -> eyre::Result<(&'static str, u32, u32)> {
    ensure!(bytes.len() <= MAX_SOURCE_BYTES, "原图超过超分大小限制");
    let format = image::guess_format(bytes)?;
    let extension = match format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Png => {
            ensure!(
                !PngDecoder::new(Cursor::new(bytes))?.is_apng()?,
                "跳过动态图片"
            );
            "png"
        }
        ImageFormat::WebP => {
            ensure!(
                !WebPDecoder::new(Cursor::new(bytes))?.has_animation(),
                "跳过动态图片"
            );
            "webp"
        }
        _ => return Err(eyre!("此图片格式不支持超分")),
    };
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions()?;
    ensure!(
        width > 0
            && height > 0
            && width <= MAX_DIMENSION
            && height <= MAX_DIMENSION
            && u64::from(width) * u64::from(height) <= MAX_PIXELS,
        "原图超过超分尺寸限制"
    );
    Ok((extension, width, height))
}

fn extract_engine(cache: &Path) -> eyre::Result<tempfile::TempDir> {
    fs::create_dir_all(cache)?;
    let directory = tempfile::Builder::new()
        .prefix("waifu2x-")
        .tempdir_in(cache)?;
    zip::ZipArchive::new(Cursor::new(ENGINE))?.extract(directory.path())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            directory.path().join(EXECUTABLE),
            fs::Permissions::from_mode(0o700),
        )?;
    }
    Ok(directory)
}

async fn infer(engine: &Path, source: &Path, output: &Path) -> eyre::Result<()> {
    let mut command = Command::new(engine.join(EXECUTABLE));
    command
        .current_dir(engine)
        .kill_on_drop(true)
        .args(["-n", "-1", "-s", "2", "-j", "1:2:1"])
        .arg("-i")
        .arg(source)
        .arg("-o")
        .arg(output)
        .arg("-m")
        .arg(engine.join(MODEL));
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let result = timeout(INFERENCE_TIMEOUT, command.output()).await??;
    ensure!(
        result.status.success() && output.is_file(),
        "Waifu2x 未生成图片"
    );
    Ok(())
}
