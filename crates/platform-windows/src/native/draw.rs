//! Pictures as pixels: the icon of an app or a picture file, with the sign of
//! a profile at its corner.

use std::path::Path;

use viareto_ui_model::is_light;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_FILL_MODE_ALTERNATE, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BRUSH_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1CreateFactory,
    ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWriteCreateFactory,
    IDWriteFactory,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICBitmapUsePremultipliedAlpha, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::WinRT::IBufferByteAccess;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows_core::{BOOL, Error, HSTRING, Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::winui::WriteableBitmap;

/// Where a picture comes from.
#[derive(Clone, Copy, Debug)]
pub enum Source<'a> {
    /// A program, a link to one, or anything else that has an icon.
    App(&'a Path),
    File(&'a Path),
}

/// What stands at the corner of a picture.
#[derive(Clone, Copy, Debug)]
pub enum Sign<'a> {
    Picture(Source<'a>),
    /// With the color under them, when it is not the accent.
    Initials(&'a str, Option<[u8; 3]>),
}

/// A square picture: four bytes for each pixel, blue first, with the colors
/// multiplied by the alpha.
#[derive(Clone, Debug)]
pub struct Pixels {
    pub side: u32,
    pub bytes: Vec<u8>,
}

const FAILED: windows_core::HRESULT = windows::Win32::Foundation::E_FAIL;

fn load(wic: &IWICImagingFactory, source: Source<'_>, side: u32) -> Result<IWICBitmapSource> {
    let picture: IWICBitmapSource = match source {
        Source::App(path) => {
            let path = HSTRING::from(path);
            let edge = i32::try_from(side).unwrap_or(256);
            // SAFETY: the text lives until the call returns, and the handle
            // of the bitmap is given back once, after its copy was made.
            unsafe {
                let item: IShellItemImageFactory = SHCreateItemFromParsingName(&path, None)?;
                let size = SIZE { cx: edge, cy: edge };
                let bitmap = item.GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
                let copy = wic.CreateBitmapFromHBITMAP(
                    bitmap,
                    HPALETTE::default(),
                    WICBitmapUsePremultipliedAlpha,
                );
                let _ = DeleteObject(bitmap.into());
                copy?.cast()?
            }
        }
        Source::File(path) => {
            let path = HSTRING::from(path);
            // SAFETY: the text lives until the call returns.
            unsafe {
                let access = windows::Win32::Foundation::GENERIC_READ;
                let cache = WICDecodeMetadataCacheOnDemand;
                let decoder = wic.CreateDecoderFromFilename(&path, None, access, cache)?;
                decoder.GetFrame(0)?.cast()?
            }
        }
    };
    fit(wic, &picture, side)
}

/// The picture with this side, in the format that Direct2D draws.
fn fit(wic: &IWICImagingFactory, source: &IWICBitmapSource, side: u32) -> Result<IWICBitmapSource> {
    // SAFETY: the objects count their references, and the calls take plain
    // numbers.
    unsafe {
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(source, side, side, WICBitmapInterpolationModeFant)?;
        let converter = wic.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        converter.cast()
    }
}

fn read(picture: &IWICBitmapSource, side: u32) -> Result<Pixels> {
    let mut bytes = vec![0_u8; side as usize * side as usize * 4];
    // SAFETY: the buffer has room for every line, and the binding passes its
    // length.
    unsafe { picture.CopyPixels(std::ptr::null(), side * 4, &mut bytes) }?;
    Ok(Pixels { side, bytes })
}

/// Draws the picture. `accent` is the color under initials: red, green and
/// blue.
pub fn draw(
    source: Source<'_>,
    sign: Option<Sign<'_>>,
    side: u32,
    accent: [u8; 3],
) -> Result<Pixels> {
    // SAFETY: the call has no conditions beside COM on this thread, and gives
    // an error without it.
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?;
    let picture = load(&wic, source, side)?;
    let Some(sign) = sign else {
        return read(&picture, side);
    };
    on_canvas(&wic, side, |canvas, _| {
        // SAFETY: the calls take objects that count their references, and
        // structures of ours that live until the call returns.
        unsafe {
            let whole = rectangle(0.0, side as f32);
            let bitmap = canvas.CreateBitmapFromWicBitmap(&picture, None)?;
            let smooth = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
            canvas.DrawBitmap(&bitmap, Some(&whole), 1.0, smooth, None);
        }
        draw_sign(&wic, canvas, sign, side, accent)
    })
}

/// Draws on an empty square with this side.
fn on_canvas(
    wic: &IWICImagingFactory,
    side: u32,
    work: impl FnOnce(&ID2D1RenderTarget, &ID2D1Factory) -> Result<()>,
) -> Result<Pixels> {
    // SAFETY: the target lives until the drawing ends, every structure is
    // filled in, and the calls take objects that count their references.
    unsafe {
        let format = &GUID_WICPixelFormat32bppPBGRA;
        let sheet = wic.CreateBitmap(side, side, format, WICBitmapCacheOnLoad)?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let canvas = factory.CreateWicBitmapRenderTarget(&sheet, &properties)?;
        canvas.BeginDraw();
        canvas.Clear(None);
        let drawn = work(&canvas, &factory);
        canvas.EndDraw(None, None)?;
        drawn?;
        read(&sheet.cast()?, side)
    }
}

/// What is drawn in one color.
#[derive(Clone, Copy, Debug)]
pub enum Drawing<'a> {
    /// The corners of its figures in a square of 16. What lies in two of them
    /// is empty.
    Shape(&'a [Vec<[f32; 2]>]),
    /// A letter of the font with the symbols of Windows.
    Symbol(&'a str),
}

/// The font of Windows 11, and the one of Windows 10.
const SYMBOLS: [PCWSTR; 2] = [w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")];

/// Draws a sign in a color: red, green and blue.
pub fn draw_in(drawing: Drawing<'_>, side: u32, color: [u8; 3]) -> Result<Pixels> {
    // SAFETY: as in `draw`.
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?;
    on_canvas(&wic, side, |canvas, factory| {
        let [r, g, b] = color.map(|part| f32::from(part) / 255.0);
        let color = D2D1_COLOR_F { r, g, b, a: 1.0 };
        let plain = D2D1_BRUSH_PROPERTIES {
            opacity: 1.0,
            transform: Matrix3x2::identity(),
        };
        // SAFETY: as in `on_canvas`. The binding passes the length of a slice.
        unsafe {
            let ink = canvas.CreateSolidColorBrush(&color, Some(&plain))?;
            match drawing {
                Drawing::Shape(figures) => {
                    let shape = factory.CreatePathGeometry()?;
                    let sink = shape.Open()?;
                    sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
                    let scale = side as f32 / 16.0;
                    let corner = |[x, y]: &[f32; 2]| Vector2 {
                        x: x * scale,
                        y: y * scale,
                    };
                    for figure in figures {
                        let Some((first, others)) = figure.split_first() else {
                            continue;
                        };
                        let others: Vec<Vector2> = others.iter().map(corner).collect();
                        sink.BeginFigure(corner(first), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLines(&others);
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    }
                    sink.Close()?;
                    canvas.FillGeometry(&shape, &ink, None);
                }
                Drawing::Symbol(letter) => {
                    let fonts: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
                    let mut all = None;
                    fonts.GetSystemFontCollection(&raw mut all, false)?;
                    let is_there = |name: &PCWSTR| {
                        let (mut at, mut is_there) = (0, BOOL::default());
                        let all = all.as_ref();
                        let looked = all
                            .map(|all| all.FindFamilyName(*name, &raw mut at, &raw mut is_there));
                        matches!(looked, Some(Ok(()))) && is_there.as_bool()
                    };
                    let name = SYMBOLS.into_iter().find(is_there).unwrap_or(SYMBOLS[1]);
                    let format = fonts.CreateTextFormat(
                        name,
                        None,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        side as f32,
                        w!(""),
                    )?;
                    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                    let letter: Vec<u16> = letter.encode_utf16().collect();
                    canvas.DrawText(
                        &letter,
                        &format,
                        &rectangle(0.0, side as f32),
                        &ink,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
        Ok(())
    })
}

fn rectangle(from: f32, to: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: from,
        top: from,
        right: to,
        bottom: to,
    }
}

fn draw_sign(
    wic: &IWICImagingFactory,
    canvas: &ID2D1RenderTarget,
    sign: Sign<'_>,
    side: u32,
    accent: [u8; 3],
) -> Result<()> {
    let small = (side * 9 / 16).max(8);
    let corner = (side - small) as f32;
    let radius = small as f32 / 2.0;
    let circle = D2D1_ELLIPSE {
        point: Vector2 {
            x: corner + radius,
            y: corner + radius,
        },
        radiusX: radius,
        radiusY: radius,
    };
    let plain = D2D1_BRUSH_PROPERTIES {
        opacity: 1.0,
        transform: Matrix3x2::identity(),
    };
    // SAFETY: as in `draw`. The text is a slice, whose length the binding
    // passes.
    unsafe {
        match sign {
            Sign::Picture(source) => {
                let face = canvas.CreateBitmapFromWicBitmap(&load(wic, source, small)?, None)?;
                let extend = D2D1_BITMAP_BRUSH_PROPERTIES {
                    extendModeX: D2D1_EXTEND_MODE_CLAMP,
                    extendModeY: D2D1_EXTEND_MODE_CLAMP,
                    interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                };
                let there = D2D1_BRUSH_PROPERTIES {
                    opacity: 1.0,
                    transform: Matrix3x2::translation(corner, corner),
                };
                let brush = canvas.CreateBitmapBrush(&face, Some(&extend), Some(&there))?;
                canvas.FillEllipse(&circle, &brush);
            }
            Sign::Initials(letters, own) => {
                let paint = own.unwrap_or(accent);
                let [red, green, blue] = paint.map(|part| f32::from(part) / 255.0);
                let color = |r, g, b| D2D1_COLOR_F { r, g, b, a: 1.0 };
                let under = canvas.CreateSolidColorBrush(&color(red, green, blue), Some(&plain))?;
                canvas.FillEllipse(&circle, &under);
                let shade = if is_light(paint) { 0.0 } else { 1.0 };
                let ink =
                    canvas.CreateSolidColorBrush(&color(shade, shade, shade), Some(&plain))?;
                let fonts: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
                // Two letters are as wide as they are high.
                let size = match letters.chars().count() {
                    0 | 1 => small as f32 * 0.68,
                    _ => small as f32 * 0.52,
                };
                let format = fonts.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_BOLD,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!(""),
                )?;
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                let letters: Vec<u16> = letters.encode_utf16().collect();
                canvas.DrawText(
                    &letters,
                    &format,
                    &rectangle(corner, side as f32),
                    &ink,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }
    Ok(())
}

/// The pixels as something that a control can show.
pub fn bitmap(pixels: &Pixels) -> Result<WriteableBitmap> {
    let side = i32::try_from(pixels.side).map_err(|_| Error::from(FAILED))?;
    let bitmap = WriteableBitmap::CreateInstanceWithDimensions(side, side)?;
    let buffer = bitmap.PixelBuffer()?;
    if (buffer.Length()? as usize) < pixels.bytes.len() {
        return Err(FAILED.into());
    }
    let access: IBufferByteAccess = buffer.cast()?;
    // SAFETY: the buffer has at least this length, and it belongs to the
    // bitmap, which lives here.
    unsafe {
        let to = access.Buffer()?;
        std::ptr::copy_nonoverlapping(pixels.bytes.as_ptr(), to, pixels.bytes.len());
    }
    bitmap.Invalidate()?;
    Ok(bitmap)
}
