use crate::{
    app::App,
    views::{self, Element, Kind::*},
};
use anyhow::{Context, Result};
use jni::{
    objects::{
        JObject, JString,
        JValueGen::{Bool, Float, Int, Object},
    },
    sys::{jfloat, jstring},
    JNIEnv,
};
use std::{path::Path, sync::Mutex};
static APP: Mutex<Option<App>> = Mutex::new(None);
fn color(c: u32) -> i32 {
    (c | 0xff000000) as i32
}
fn resource(e: &mut JNIEnv, ctx: &JObject, name: &str, kind: &str) -> Result<i32> {
    thread_local! { static RES:std::cell::RefCell<std::collections::HashMap<String,i32>>=std::cell::RefCell::new(std::collections::HashMap::new()); }
    let key = format!("{kind}/{name}");
    if let Some(id) = RES.with(|r| r.borrow().get(&key).copied()) {
        return Ok(id);
    }
    let id = resource_id(e, ctx, name, kind)?;
    RES.with(|r| r.borrow_mut().insert(key, id));
    Ok(id)
}
fn resource_id(e: &mut JNIEnv, ctx: &JObject, name: &str, kind: &str) -> Result<i32> {
    let resources = e
        .call_method(
            ctx,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let n = e.new_string(name)?;
    let k = e.new_string(kind)?;
    let pkg = e
        .call_method(ctx, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?;
    Ok(e.call_method(
        &resources,
        "getIdentifier",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
        &[Object(&n), Object(&k), Object(&pkg)],
    )?
    .i()?)
}
fn make<'a>(
    e: &mut JNIEnv<'a>,
    ctx: &JObject,
    node: &Element,
    d: f32,
    root: &Path,
    face: usize,
) -> Result<JObject<'a>> {
    let dp = |x: i32| {
        if x > 0 {
            (d * x as f32).round() as i32
        } else {
            x
        }
    };
    let class = match &node.kind {
        Row | Column => "LinearLayout",
        Scroll => "ScrollView",
        Rail => "HorizontalScrollView",
        Layer => "FrameLayout",
        Text(..) => "TextView",
        Icon(..) | Photo(..) => "ImageView",
        Board(..) => "PaperView",
        Seek(..) => "SeekBar",
        Input(..) => "EditText",
    };
    let v = e.new_object(
        if matches!(node.kind, Board(..)) {
            "iq/mustamsakati/paperstable/PaperView".into()
        } else if node.action == "corner" {
            "iq/mustamsakati/paperstable/CropImage".into()
        } else if matches!(node.action.as_str(), "wipe" | "magnify") {
            "iq/mustamsakati/paperstable/CompareImage".into()
        } else {
            format!("android/widget/{class}")
        },
        "(Landroid/content/Context;)V",
        &[Object(ctx)],
    )?;
    macro_rules! call { ($name:literal,$sig:literal,$($x:expr),*) => { e.call_method(&v,$name,$sig,&[$($x),*])? }; }
    call!("setLayoutDirection", "(I)V", Int(1));
    if node.native_id > 0 {
        call!("setId", "(I)V", Int(node.native_id));
    }
    if node.bg != 0 || node.border != 0 {
        let bg = e.new_object("android/graphics/drawable/GradientDrawable", "()V", &[])?;
        let fill = if node.bg == 0 {
            0
        } else {
            ((node.opacity as u32) << 24 | node.bg) as i32
        };
        e.call_method(&bg, "setColor", "(I)V", &[Int(fill)])?;
        if node.border != 0 {
            e.call_method(
                &bg,
                "setStroke",
                "(II)V",
                &[Int(dp(1)), Int(color(node.border))],
            )?;
        }
        e.call_method(
            &bg,
            "setCornerRadius",
            "(F)V",
            &[Float(dp(node.radius) as f32)],
        )?;
        call!(
            "setBackground",
            "(Landroid/graphics/drawable/Drawable;)V",
            Object(&bg)
        );
        if node.radius > 0 {
            call!("setClipToOutline", "(Z)V", Bool(1));
        }
    }
    if node.shadow > 0 {
        call!("setElevation", "(F)V", Float(dp(node.shadow) as f32));
    }
    if node.blur {
        let mode = e
            .get_static_field(
                "android/graphics/Shader$TileMode",
                "CLAMP",
                "Landroid/graphics/Shader$TileMode;",
            )?
            .l()?;
        let blur = e
            .call_static_method(
                "android/graphics/RenderEffect",
                "createBlurEffect",
                "(FFLandroid/graphics/Shader$TileMode;)Landroid/graphics/RenderEffect;",
                &[Float(3. * d), Float(3. * d), Object(&mode)],
            )?
            .l()?;
        call!(
            "setRenderEffect",
            "(Landroid/graphics/RenderEffect;)V",
            Object(&blur)
        );
        call!("setImportantForAccessibility", "(I)V", Int(4));
    }
    let m = dp(node.pad);
    if !matches!(node.kind, Seek(..)) && (m > 0 || matches!(node.kind, Input(..))) {
        call!("setPadding", "(IIII)V", Int(m), Int(m), Int(m), Int(m));
    }
    match &node.kind {
        Column | Row | Scroll | Layer | Rail => {
            let row = matches!(node.kind, Row);
            if matches!(node.kind, Scroll) {
                call!("setId", "(I)V", Int(7101));
                call!("setFillViewport", "(Z)V", Bool(1));
            } else if matches!(node.kind, Rail) {
                call!("setHorizontalScrollBarEnabled", "(Z)V", Bool(0));
                call!("setFillViewport", "(Z)V", Bool(1));
            } else if !matches!(node.kind, Layer) {
                call!("setOrientation", "(I)V", Int((!row) as i32));
                call!(
                    "setGravity",
                    "(I)V",
                    Int(if node.center {
                        17
                    } else if row {
                        0x800013
                    } else {
                        0x800033
                    })
                );
            }
            for child in &node.kids {
                e.with_local_frame(64, |env| -> Result<()> {
                    let item = make(env, ctx, child, d, root, face)?;
                    if matches!(node.kind, Layer) {
                        let lp = env.new_object(
                            "android/widget/FrameLayout$LayoutParams",
                            "(III)V",
                            &[Int(dp(child.w)), Int(dp(child.h)), Int(child.align)],
                        )?;
                        let gap = dp(child.margin);
                        env.call_method(
                            &lp,
                            "setMargins",
                            "(IIII)V",
                            &[Int(gap), Int(gap), Int(gap), Int(gap)],
                        )?;
                        env.call_method(
                            &v,
                            "addView",
                            "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                            &[Object(&item), Object(&lp)],
                        )?;
                    } else if matches!(node.kind, Scroll | Rail) {
                        env.call_method(
                            &v,
                            "addView",
                            "(Landroid/view/View;II)V",
                            &[
                                Object(&item),
                                Int(if matches!(node.kind, Rail) { -2 } else { -1 }),
                                Int(-2),
                            ],
                        )?;
                    } else {
                        let mut w = dp(child.w);
                        let mut h = dp(child.h);
                        if child.weight {
                            if row {
                                w = 0
                            } else {
                                h = 0
                            }
                        }
                        let lp = env.new_object(
                            "android/widget/LinearLayout$LayoutParams",
                            "(IIF)V",
                            &[Int(w), Int(h), Float(if child.weight { 1. } else { 0. })],
                        )?;
                        let g = dp(child.margin);
                        env.call_method(
                            &lp,
                            "setMargins",
                            "(IIII)V",
                            &[Int(g), Int(g), Int(g), Int(g)],
                        )?;
                        env.call_method(
                            &v,
                            "addView",
                            "(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V",
                            &[Object(&item), Object(&lp)],
                        )?;
                    }
                    Ok(())
                })?;
            }
        }
        Text(..) | Input(..) => {
            let (s, sz, bold) = match &node.kind {
                Text(s, sz, bold) => (s, *sz, *bold),
                Input(s, password) => {
                    call!("setId", "(I)V", Int(7102));
                    call!("setSingleLine", "(Z)V", Bool(1));
                    if *password {
                        call!("setSaveEnabled", "(Z)V", Bool(0));
                        call!("setImportantForAutofill", "(I)V", Int(2));
                    }
                    call!(
                        "setInputType",
                        "(I)V",
                        Int(if *password { 0x81 } else { 1 })
                    );
                    (s, 17, false)
                }
                _ => unreachable!(),
            };
            if s.contains(" / ") {
                call!("setTextDirection", "(I)V", Int(3));
            }
            let text = e.new_string(s)?;
            call!("setText", "(Ljava/lang/CharSequence;)V", Object(&text));
            call!("setTextSize", "(F)V", Float(sz as f32));
            call!("setTextColor", "(I)V", Int(color(node.ink)));
            call!(
                "setGravity",
                "(I)V",
                Int(if node.center { 17 } else { 0x800013 })
            );
            call!("setIncludeFontPadding", "(Z)V", Bool(0));
            if node.fit {
                call!("setMaxLines", "(I)V", Int(1));
                call!(
                    "setAutoSizeTextTypeUniformWithConfiguration",
                    "(IIII)V",
                    Int(8),
                    Int(sz),
                    Int(1),
                    Int(2)
                );
            }
            let families = [
                ["plex", "strong"],
                ["almarai", "almarai_bold"],
                ["tajawal", "tajawal_bold"],
                ["amiri", "amiri_bold"],
            ];
            let font_id = resource(e, ctx, families[face][usize::from(bold)], "font")?;
            if font_id > 0 {
                let f = e
                    .call_method(
                        ctx,
                        "getResources",
                        "()Landroid/content/res/Resources;",
                        &[],
                    )?
                    .l()?;
                let font = e
                    .call_method(
                        f,
                        "getFont",
                        "(I)Landroid/graphics/Typeface;",
                        &[Int(font_id)],
                    )?
                    .l()?;
                call!(
                    "setTypeface",
                    "(Landroid/graphics/Typeface;)V",
                    Object(&font)
                );
            }
        }
        Icon(name) => {
            let id = resource(e, ctx, name, "drawable")?;
            if node.w > 0 && (*name == "printer_id" || name.starts_with("card")) {
                e.call_static_method(
                    "iq/mustamsakati/paperstable/Host",
                    "artwork",
                    "(Landroid/widget/ImageView;III)V",
                    &[
                        Object(&v),
                        Int(id),
                        Int(dp(node.w).max(1)),
                        Int(if *name == "printer_id" { 864 } else { 768 }),
                    ],
                )?;
            } else {
                call!("setImageResource", "(I)V", Int(id));
            }
            if node.ink != 0 {
                call!("setColorFilter", "(I)V", Int(color(node.ink)));
            }
            if node.desc.is_empty() && matches!(*name, "archive" | "sliders_horizontal" | "camera")
            {
                let desc = e.new_string(match *name {
                    "archive" => "الأرشيف",
                    "sliders_horizontal" => "الإعدادات",
                    "camera" => "الكاميرا",
                    _ => "",
                })?;
                call!(
                    "setContentDescription",
                    "(Ljava/lang/CharSequence;)V",
                    Object(&desc)
                );
            }
        }
        Board(data, sheet) => {
            let plan = e.new_float_array(data.len() as i32)?;
            e.set_float_array_region(&plan, 0, data)?;
            call!("configure", "([FI)V", Object(&plan), Int(*sheet as i32));
        }
        Photo(path) => {
            if node.art {
                let scale = e
                    .get_static_field(
                        "android/widget/ImageView$ScaleType",
                        "FIT_XY",
                        "Landroid/widget/ImageView$ScaleType;",
                    )?
                    .l()?;
                call!(
                    "setScaleType",
                    "(Landroid/widget/ImageView$ScaleType;)V",
                    Object(&scale)
                );
            }
            if node.action == "magnify" {
                e.call_method(&v, "magnify", "()V", &[])?;
            }
            if node.action == "wipe" {
                let name = e.new_string("before.jpg")?;
                let original = e
                    .call_method(
                        ctx,
                        "image",
                        "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
                        &[Object(&name)],
                    )?
                    .l()?;
                call!(
                    "configure",
                    "(Landroid/graphics/Bitmap;)V",
                    Object(&original)
                );
            }
            let key = e.new_string(path)?;
            if path.starts_with("thumb-") {
                e.call_method(
                    ctx,
                    "bindThumbnail",
                    "(Landroid/widget/ImageView;Ljava/lang/String;)V",
                    &[Object(&v), Object(&key)],
                )?;
            } else {
                let bitmap = e
                    .call_method(
                        ctx,
                        "image",
                        "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
                        &[Object(&key)],
                    )?
                    .l()?;
                call!(
                    "setImageBitmap",
                    "(Landroid/graphics/Bitmap;)V",
                    Object(&bitmap)
                );
            }
        }
        Seek(index, amount) => {
            let tint = e
                .call_static_method(
                    "android/content/res/ColorStateList",
                    "valueOf",
                    "(I)Landroid/content/res/ColorStateList;",
                    &[Int(color(node.ink))],
                )?
                .l()?;
            call!(
                "setThumbTintList",
                "(Landroid/content/res/ColorStateList;)V",
                Object(&tint)
            );
            call!(
                "setProgressTintList",
                "(Landroid/content/res/ColorStateList;)V",
                Object(&tint)
            );
            call!("setMax", "(I)V", Int(100));
            call!("setProgress", "(I)V", Int(*amount as i32));
            let tag = e
                .call_static_method(
                    "java/lang/Integer",
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    &[Int(*index as i32)],
                )?
                .l()?;
            call!("setTag", "(Ljava/lang/Object;)V", Object(&tag));
            call!(
                "setOnSeekBarChangeListener",
                "(Landroid/widget/SeekBar$OnSeekBarChangeListener;)V",
                Object(ctx)
            );
        }
    }
    if !node.desc.is_empty() {
        let t = e.new_string(&node.desc)?;
        call!(
            "setContentDescription",
            "(Ljava/lang/CharSequence;)V",
            Object(&t)
        );
    }
    if !node.action.is_empty() && !matches!(node.action.as_str(), "wipe" | "magnify" | "corner") {
        let tag = e.new_string(&node.action)?;
        call!("setTag", "(Ljava/lang/Object;)V", Object(&tag));
        if node.touch {
            call!(
                "setOnTouchListener",
                "(Landroid/view/View$OnTouchListener;)V",
                Object(ctx)
            );
        } else {
            call!(
                "setOnClickListener",
                "(Landroid/view/View$OnClickListener;)V",
                Object(ctx)
            );
            if node.h == -2 {
                call!("setMinimumHeight", "(I)V", Int(dp(40)));
            }
            call!("setFocusable", "(Z)V", Bool(1));
            if node.opacity == 255 {
                e.call_method(ctx, "feedback", "(Landroid/view/View;)V", &[Object(&v)])?;
            }
        }
    }
    Ok(v)
}
fn configure_crop(e: &mut JNIEnv, ctx: &JObject, v: &JObject, app: &App) -> Result<()> {
    let q = crate::app::display_quad(app.page()?);
    let values: [f32; 8] = std::array::from_fn(|i| q[i / 2][i % 2] as f32);
    let coords = e.new_float_array(8)?;
    e.set_float_array_region(&coords, 0, &values)?;
    let label = e.new_string(views::GRIPS[app.corner])?;
    let key = e.new_string("preview.jpg")?;
    let image = e
        .call_method(
            ctx,
            "image",
            "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
            &[Object(&key)],
        )?
        .l()?;
    e.call_method(
        v,
        "configure",
        "(Landroid/graphics/Bitmap;[FILjava/lang/String;ZZZZI)V",
        &[
            Object(&image),
            Object(&coords),
            Int(app.corner as i32),
            Object(&label),
            Bool(app.inspect as u8),
            Bool(app.snap as u8),
            Bool(!app.history.is_empty() as u8),
            Bool(!app.redo.is_empty() as u8),
            Int(app.weak_side().map_or(-1, |i| i as i32)),
        ],
    )?;
    Ok(())
}
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_CropImage_moveHandle(
    e: JNIEnv,
    _ctx: JObject,
    start: jni::objects::JFloatArray,
    coords: jni::objects::JFloatArray,
    which: i32,
    dx: f32,
    dy: f32,
    aspect: f32,
) {
    let mut raw = [0f32; 8];
    if e.get_float_array_region(&start, 0, &mut raw).is_err() {
        return;
    }
    let q = [0, 1, 2, 3].map(|i| [raw[i * 2] as f64, raw[i * 2 + 1] as f64]);
    let dest = crate::geometry::drag(q, which as usize, dx as f64, dy as f64, aspect as f64);
    for (r, v) in raw.iter_mut().zip(dest.into_iter().flatten()) {
        *r = v as f32;
    }
    let _ = e.set_float_array_region(&coords, 0, &raw);
}
fn panel_style(e: &mut JNIEnv, ctx: &JObject, app: &App, camera: bool) -> Result<()> {
    let colors = views::palette(&app.lib, camera).map(color);
    let data = e.new_int_array(colors.len() as i32)?;
    e.set_int_array_region(&data, 0, &colors)?;
    e.call_method(
        ctx,
        "panelStyle",
        "([II)V",
        &[Object(&data), Int(app.lib.font as i32)],
    )?;
    Ok(())
}
fn render(e: &mut JNIEnv, ctx: &JObject, d: f32) -> Result<()> {
    let lock = APP.lock().unwrap_or_else(|x| x.into_inner());
    let app = lock.as_ref().context("تعذّر تحميل المكتبة")?;
    let crop = app.screen == crate::app::Screen::Crop;
    // Commit eight coordinates to the current canvas without rebuilding the
    // Android hierarchy, decoding a JPEG or invalidating the bitmap texture.
    if crop && app.preserve {
        let current = e
            .call_method(ctx, "findViewById", "(I)Landroid/view/View;", &[Int(7600)])?
            .l()?;
        if !current.is_null()
            && e.is_instance_of(&current, "iq/mustamsakati/paperstable/CropImage")?
        {
            return configure_crop(e, ctx, &current, app);
        }
    }
    panel_style(e, ctx, app, false)?;
    let tree = views::tree(app)?;
    let view = make(e, ctx, &tree, d, &app.root, app.lib.font as usize)?;
    if crop {
        let v = e
            .call_method(
                &view,
                "findViewById",
                "(I)Landroid/view/View;",
                &[Int(7600)],
            )?
            .l()?;
        configure_crop(e, ctx, &v, app)?;
    }
    let scroll = e
        .call_method(
            &view,
            "findViewById",
            "(I)Landroid/view/View;",
            &[Int(7101)],
        )?
        .l()?;
    let field = e
        .call_method(
            &view,
            "findViewById",
            "(I)Landroid/view/View;",
            &[Int(7102)],
        )?
        .l()?;
    e.call_method(
        ctx,
        "present",
        "(Landroid/view/View;Landroid/widget/ScrollView;Landroid/widget/EditText;ZZZ)V",
        &[
            Object(&view),
            Object(&scroll),
            Object(&field),
            Bool(app.preserve as u8),
            Bool((app.lib.protect || app.lib.ask_unlock || app.lib.access.is_some()) as u8),
            Bool(app.lib.night as u8),
        ],
    )?;
    Ok(())
}
fn bitmap<'a>(e: &mut JNIEnv<'a>, im: &image::RgbImage) -> Result<JObject<'a>> {
    let (w, h) = im.dimensions();
    let argb: Vec<i32> = im
        .as_raw()
        .chunks_exact(3)
        .map(|p| i32::from_be_bytes([255, p[0], p[1], p[2]]))
        .collect();
    let pixels = e.new_int_array(argb.len() as i32)?;
    e.set_int_array_region(&pixels, 0, &argb)?;
    Ok(e.call_static_method(
        "iq/mustamsakati/paperstable/Host",
        "pixels",
        "([III)Landroid/graphics/Bitmap;",
        &[Object(&pixels), Int(w as i32), Int(h as i32)],
    )?
    .l()?)
}
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Host_live(
    mut e: JNIEnv,
    _ctx: JObject,
    idx: i32,
    value: i32,
) -> jni::sys::jobject {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let frame = APP.lock().ok()?.as_ref()?.live(idx as usize, value as u8)?;
        bitmap(&mut e, &frame).ok().map(|v| v.into_raw())
    }))
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Host_previewV4(
    mut e: JNIEnv,
    _ctx: JObject,
    values: jni::objects::JIntArray,
) -> jni::sys::jobject {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut params = [0; 7];
        e.get_int_array_region(&values, 0, &mut params).ok()?;
        let frame = APP
            .lock()
            .ok()?
            .as_ref()?
            .live_v4(params.map(|v| v.clamp(0, 100) as u8))?;
        bitmap(&mut e, &frame).ok().map(|b| b.into_raw())
    }))
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}
fn dispatch(
    e: &mut JNIEnv,
    ctx: &JObject,
    root: JString,
    action: JString,
    value: JString,
) -> Result<String> {
    crate::android_vision::init(e);
    let base: String = e.get_string(&root)?.into();
    let tag: String = e.get_string(&action)?.into();
    let data: String = e.get_string(&value)?.into();
    let mut state = APP.lock().unwrap_or_else(|x| x.into_inner());
    if tag == "upgrade_v4" {
        crate::legacy::upgrade(Path::new(&base), &data)?;
        return Ok(String::new());
    }
    if state.is_none() {
        *state = Some(App::load(Path::new(&base))?);
    }
    let app = state.as_mut().unwrap();
    let cmd = app.event(&tag, &data)?;
    if tag.starts_with("place:") {
        return Ok(cmd);
    }
    use crate::app::Screen::*;
    let group = match app.screen {
        Edit | Filters | Crop | Mask => 1,
        Quality if app.modal_back == Edit => 1,
        Preview | Paper => 2,
        _ => 0,
    };
    e.call_method(ctx, "beginFrames", "(I)V", &[Int(group)])?;
    if group == 2 && !app.frames.is_empty() {
        e.call_method(ctx, "newSheet", "()V", &[])?;
    }
    for (name, im) in std::mem::take(&mut app.frames) {
        e.with_local_frame(15, |e| -> Result<()> {
            let key = e.new_string(name)?;
            let bm = bitmap(e, &im)?;
            e.call_method(
                ctx,
                "frame",
                "(Ljava/lang/String;Landroid/graphics/Bitmap;)V",
                &[Object(&key), Object(&bm)],
            )?;
            Ok(())
        })?;
    }
    let op = tag.split(':').next().unwrap_or("");
    if app.screen == Edit
        && cmd.is_empty()
        && !app.zoom
        && tag != "preset:0"
        && matches!(op, "preset" | "slider" | "tool")
    {
        let adj = app.page()?.adjust;
        let idx = app.selector;
        return Ok(format!(
            "#{}:{}:{}:{}",
            adj.mode,
            idx,
            adj.values[idx],
            crate::enhance::LABELS[idx]
        ));
    }
    Ok(cmd)
}
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Host_dispatch(
    mut e: JNIEnv,
    _ctx: JObject,
    root: JString,
    tag: JString,
    value: JString,
) -> jstring {
    let msg = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dispatch(&mut e, &_ctx, root, tag, value)
    }))
    .unwrap_or_else(|_| Err(anyhow::anyhow!("حدث خطأ في المعالجة")))
    .unwrap_or_else(|err| format!("toast:{err}"));
    e.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Host_render(
    mut e: JNIEnv,
    ctx: JObject,
    d: jfloat,
) {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render(&mut e, &ctx, d)));
    if !matches!(r, Ok(Ok(()))) {
        if e.exception_check().unwrap_or(false) {
            let _ = e.exception_describe();
            let _ = e.exception_clear();
        }
        if let Ok(s) = e.new_string("تعذّر عرض الصفحة. أعد فتح التطبيق.")
        {
            let _ = e.call_method(&ctx, "error", "(Ljava/lang/String;)V", &[Object(&s)]);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Scanner_setup(
    mut e: JNIEnv,
    ctx: JObject,
    d: jfloat,
) -> jni::sys::jint {
    let result = (|| -> Result<i32> {
        let lock = APP.lock().unwrap_or_else(|x| x.into_inner());
        let a = lock.as_ref().context("جلسة منتهية")?;
        let doc = a.current()?;
        let continuous = doc.kind == 8 && a.source != "guess" && !a.source.starts_with("replace-");
        panel_style(&mut e, &ctx, a, true)?;
        let tree = views::scanner(&doc.name, continuous);
        let view = make(&mut e, &ctx, &tree, d, &a.root, a.lib.font as usize)?;
        e.call_method(
            &ctx,
            "setContentView",
            "(Landroid/view/View;)V",
            &[Object(&view)],
        )?;
        e.call_method(
            &ctx,
            "defaults",
            "(ZZ)V",
            &[
                Bool(a.lib.prefs.steady as u8),
                Bool(a.lib.prefs.burst as u8),
            ],
        )?;
        Ok(if continuous {
            1
        } else if crate::library::is_card(doc.kind) {
            2
        } else {
            0
        })
    })();
    if result.is_err() {
        if e.exception_check().unwrap_or(false) {
            let _ = e.exception_describe();
        }
        let _ = e.exception_clear();
    }
    result.unwrap_or(-1)
}

// Read color and luma from a downsampled NV21 frame. Return on-screen guidance and four corners.
// Preview frames never leave memory.
#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Scanner_measure(
    e: JNIEnv,
    _ctx: JObject,
    data: jni::objects::JByteArray,
    w: i32,
    h: i32,
    rotation: i32,
    mode: i32,
) -> jni::sys::jfloatArray {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
        anyhow::ensure!(
            (32..=4096).contains(&w) && (32..=4096).contains(&h),
            "invalid frame"
        );
        let (w, h) = (w as usize, h as usize);
        anyhow::ensure!(w % 2 == 0 && h % 2 == 0);
        let mut buf = vec![0i8; w * h * 3 / 2];
        e.get_byte_array_region(&data, 0, &mut buf)?;
        let step = (w.max(h) / 400).max(1);
        let rgb = image::RgbImage::from_fn((w / step) as u32, (h / step) as u32, |x, y| {
            let (x, y) = (x as usize * step, y as usize * step);
            let uv = w * h + (y / 2) * w + (x & !1);
            let y = 298 * (buf[y * w + x] as u8 as i32 - 16).max(0);
            let v = buf[uv] as u8 as i32 - 128;
            let u = buf[uv + 1] as u8 as i32 - 128;
            let channel = |delta: i32| ((y + delta + 128) >> 8).clamp(0, 255) as u8;
            image::Rgb([
                channel(409 * v),
                channel(-100 * u - 208 * v),
                channel(516 * u),
            ])
        });
        let im = match rotation {
            90 => image::imageops::rotate90(&rgb),
            180 => image::imageops::rotate180(&rgb),
            270 => image::imageops::rotate270(&rgb),
            _ => rgb,
        };
        let quality = crate::enhance::quality(&im);
        let crop = crate::geometry::viewfinder(&im, mode == 2);
        let mut values = [0f32; 9];
        values[0] = if quality.light < 70 {
            1.
        } else if quality.light > 230 {
            2.
        } else if crop == crate::geometry::FULL {
            0.
        } else if quality.detail < 9 {
            3.
        } else {
            4.
        };
        for (i, v) in crop.into_iter().flatten().enumerate() {
            values[i + 1] = v as f32;
        }
        let out = e.new_float_array(9)?;
        e.set_float_array_region(&out, 0, &values)?;
        Ok(out.into_raw())
    }));
    result
        .ok()
        .and_then(|s| s.ok())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Scanner_score(
    e: JNIEnv,
    _ctx: JObject,
    pixels: jni::objects::JIntArray,
    w: i32,
    h: i32,
) -> f64 {
    if w < 4 || h < 4 || w > 4096 || h > 4096 {
        return 0.;
    }
    let mut data = vec![0i32; (w * h) as usize];
    if e.get_int_array_region(&pixels, 0, &mut data).is_err() {
        return 0.;
    }
    let levels: Vec<u8> = data
        .into_iter()
        .map(|v| {
            let [_, r, g, b] = v.to_be_bytes();
            crate::enhance::lum(&image::Rgb([r, g, b]))
        })
        .collect();
    crate::enhance::sharpness(&levels, w as usize, h as usize)
}

#[no_mangle]
pub extern "system" fn Java_iq_mustamsakati_paperstable_Host_privateCopy<'local>(
    mut e: JNIEnv<'local>,
    _ctx: JObject,
    options: JObject<'local>,
) -> jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
        let state = APP.lock().unwrap_or_else(|x| x.into_inner());
        crate::android_pdf::export(&mut e, options, state.as_ref().context("لا يوجد مستند")?)
    }));
    if e.exception_check().unwrap_or(true) {
        let _ = e.exception_clear();
    }
    result
        .ok()
        .and_then(|r| r.ok())
        .and_then(|s| e.new_string(s).ok())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
