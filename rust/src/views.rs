// Declarative, native Android view tree. Business actions are interpreted only by app.rs.
use crate::{
    app::{App, Screen::*},
    enhance::{LABELS, PRESETS},
    library::*,
    pdf,
};
use anyhow::Result;
#[derive(Debug)]
pub enum Kind {
    Column,
    Layer,
    Rail,
    Row,
    Scroll,
    Text(String, i32, bool),
    Icon(&'static str),
    Photo(String),
    Board(Vec<f32>, usize),
    Seek(usize, u8),
    Input(String, bool),
}
use self::Kind::*;
#[derive(Debug)]
pub struct Element {
    pub kind: Kind,
    pub native_id: i32,
    pub kids: Vec<Element>,
    pub bg: u32,
    pub ink: u32,
    pub radius: i32,
    pub pad: i32,
    pub w: i32,
    pub h: i32,
    pub margin: i32,
    pub action: String,
    pub weight: bool,
    pub center: bool,
    pub touch: bool,
    pub align: i32,
    pub border: u32,
    pub shadow: i32,
    pub opacity: u8,
    pub blur: bool,
    pub art: bool,
    pub fit: bool,
    pub desc: String,
}
type E = Element;
const WHITE: u32 = 0xffffff;
impl Element {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            native_id: 0,
            kids: vec![],
            bg: 0,
            ink: 0,
            radius: 0,
            pad: 0,
            w: -1,
            h: -2,
            margin: 0,
            action: String::new(),
            weight: false,
            center: false,
            touch: false,
            align: 17,
            border: 0,
            shadow: 0,
            opacity: 255,
            blur: false,
            art: false,
            fit: false,
            desc: String::new(),
        }
    }
    fn id(mut self, id: i32) -> Self {
        self.native_id = id;
        self
    }
    fn at(mut self, g: i32) -> Self {
        self.align = g;
        self
    }
    fn border(mut self, c: u32) -> Self {
        self.border = c;
        self
    }
    fn shadow(mut self, k: i32) -> Self {
        self.shadow = k;
        self
    }
    fn opacity(mut self, k: u8) -> Self {
        self.opacity = k;
        self
    }
    fn blur(mut self) -> Self {
        self.blur = true;
        self
    }
    fn art(mut self) -> Self {
        self.art = true;
        self
    }
    fn fit(mut self) -> Self {
        self.fit = true;
        self
    }
    fn desc(mut self, s: &str) -> Self {
        self.desc = s.into();
        self
    }
    fn color(mut self, c: u32) -> Self {
        self.ink = c;
        self
    }
    fn fill(mut self, bg: u32, r: i32, p: i32) -> Self {
        self.bg = bg;
        self.radius = r;
        self.pad = p;
        self
    }
    fn act(mut self, action: impl Into<String>) -> Self {
        self.action = action.into();
        self
    }
    fn mid(mut self) -> Self {
        self.center = true;
        self
    }
    fn flex(mut self) -> Self {
        self.weight = true;
        self
    }
    fn size(mut self, w: i32, h: i32) -> Self {
        self.w = w;
        self.h = h;
        self
    }
    fn gap(mut self, n: i32) -> Self {
        self.margin = n;
        self
    }
    fn add(mut self, v: Vec<E>) -> Self {
        self.kids = v;
        self
    }
}
fn col(kids: Vec<E>) -> E {
    E::new(Column).add(kids)
}
fn row(mut kids: Vec<E>) -> E {
    // A sibling with MATCH_PARENT would collapse a weighted title to zero pixels
    // and force a separate line for each glyph. Only weighted children grow.
    for item in &mut kids {
        if !item.weight && item.w == -1 {
            item.w = -2;
        }
    }
    E::new(Row).add(kids)
}
fn icon(name: &'static str, w: i32, h: i32, c: u32) -> E {
    E::new(Icon(name)).size(w, h).color(c)
}
fn label(text: impl Into<String>, size: i32, bold: bool) -> E {
    E::new(Text(text.into(), size, bold))
}
fn photo(path: impl Into<String>, h: i32) -> E {
    E::new(Photo(path.into())).size(-1, h)
}
fn space(h: i32) -> E {
    col(vec![]).size(-1, h)
}
fn layer(kids: Vec<E>) -> E {
    E::new(Layer).add(kids)
}
fn xspace(n: i32) -> E {
    col(vec![]).size(n, 1)
}
fn grade(d: &Doc) -> u32 {
    d.pages
        .iter()
        .map(|p| {
            let detail = p.quality.detail as u32;
            let light = p.quality.light as u32;
            ((detail.min(85) * 55 / 85) + 45u32.saturating_sub(light.abs_diff(190) / 4)).min(99)
        })
        .min()
        .unwrap_or(0)
}
fn pill(id: &'static str, text: &str, ink: u32, color: u32, op: &str, h: i32) -> E {
    row(vec![
        icon(id, 20, 20, ink),
        xspace(7),
        label(text, 14, true).size(-2, -2).color(ink),
    ])
    .mid()
    .size(-1, h)
    .gap(3)
    .fill(color, if h > 47 { 13 } else { 9 }, 3)
    .act(op)
}
fn flat(id: &'static str, text: &str, ink: u32, op: &str) -> E {
    pill(id, text, ink, 0, op, 43)
}
pub const GRIPS: [&str; 8] = [
    "أعلى اليسار",
    "أعلى اليمين",
    "أسفل اليمين",
    "أسفل اليسار",
    "الضلع العلوي",
    "الضلع الأيمن",
    "الضلع السفلي",
    "الضلع الأيسر",
];
const COLORS: [u32; 8] = [
    0x2048a6, 0x7736bd, 0x087b69, 0xba3640, 0x856220, 0xb21f71, 0x006b91, 0x43536b,
];

// Android sheets receive these exact display colours, including custom accents.
pub fn palette(l: &Library, camera: bool) -> [u32; 10] {
    let dark = l.night || camera;
    let tone = l.accent.unwrap_or([2, 0, 4][l.theme]);
    let accent = COLORS[tone];
    let fill = if dark { 0x1a1b1e } else { 0xf4f7fa };
    let line_color = if dark { 0x26272b } else { 0xe1e8ed };
    let primary = if dark {
        [0x78e4ce, 0xb3ccff, 0xf5cb83][l.theme]
    } else {
        accent
    };
    let (bg, surface, ink, sub, soft, danger) = if dark {
        (0xff000000, 0x121315, 0xf8f9fc, 0xbac2d0, 0x20242b, 0xffaaa8)
    } else {
        (
            [0xf4f7fa, 0xeef3fb, 0xf8f5f0][l.theme],
            WHITE,
            [0x112637, 0x101e42, 0x2f2333][l.theme],
            0x5a6a7c,
            [0xe1f4f0, 0xe6eeff, 0xf7ead6][l.theme],
            0xb12334,
        )
    };
    [
        bg, surface, ink, sub, soft, danger, fill, line_color, primary, accent,
    ]
}
pub fn tree(a: &App) -> Result<E> {
    scene(a, a.screen)
}
fn scene(a: &App, screen: crate::app::Screen) -> Result<E> {
    let sheet = matches!(
        screen,
        Design | Kind | Paper | About | Quality | Order | Batch | ConfirmClear
    );
    let l = &a.lib;
    let dark = l.night;
    let tone = l.accent.unwrap_or([2, 0, 4][l.theme]);
    let colors = COLORS;
    let [bg, surface, ink, sub, soft, danger, fill, line_color, primary, accent] =
        palette(l, false);
    let pro = l.theme == 1;
    let lux = l.theme == 2;
    let radius = [22, 13, 25][l.theme];
    let brand = [0x065e59, 0x122f68, 0x1e2139][l.theme];
    let ib = |id, op: &str, alt: &str| icon(id, 42, 42, ink).fill(0, 0, 10).act(op).desc(alt);
    let title = |s: &str| label(s, 18, true).color(ink);
    let hint = |s: &str| label(s, 13, false).color(sub);
    let card = |v: Vec<E>| col(v).fill(surface, 18, 13).gap(4);
    let btn = |s: &str, action: &str| {
        label(s, 14, true)
            .color(primary)
            .mid()
            .fill(soft, 12, 9)
            .gap(3)
            .act(action)
    };
    let main = |s: &str, action: &str| btn(s, action).color(WHITE).fill(accent, 13, 11);
    let alert = |s: &str, action: &str| btn(s, action).color(danger).fill(surface, 12, 10);
    let paper = || {
        row(PAPERS
            .iter()
            .enumerate()
            .map(|(i, (name, _, _))| {
                let tag = format!("paper:{i}");
                if l.paper == i {
                    main(name, &tag)
                } else {
                    btn(name, &tag)
                }
                .flex()
            })
            .collect())
    };
    let mut v = vec![];
    let mut foot = vec![];

    let heading = match screen {
        Folder => "مجلد المستمسك",
        Organizer => "مكتبة المستمسكات",
        Category => "تغيير نوع المستمسك",
        Design => "تصميم الواجهة",
        Order => "ترتيب الطباعة",
        Paper => "إعداد الورق",
        About => "عن مستمسكاتي",
        Quality => "فحص جودة الصورة",
        Batch => "عدة بطاقات",
        ConfirmClear => "مسح جميع المستندات؟",
        Home => "مستمسكاتي",
        Kind => match a.source.as_str() {
            "camera" => "تصوير مستمسك",
            "gallery" => "اختيار من المعرض",
            _ => "نوع المستمسك",
        },
        Book => "ترتيب الصفحات",
        Edit => "تحسين الصورة",
        Crop => "ضبط الحواف",
        Mask => "حجب المعلومات",
        Delete => "حذف صفحة",
        Archive => "أرشيف PDF",
        DeletePdf => "حذف ملف PDF",
        Trash => "سلة المحذوفات",
        Settings => "الإعدادات",
        Preview => "معاينة الطباعة",
        Backup => "نسخة مشفّرة",
        Restore => "استعادة نسخة",
        Rename => "اسم المستند",
        Locked => "مستمسكاتي",
        UnlockArchive | PasswordSetup => "كلمة مرور الأرشيف",
        Filters => "كل الفلاتر",
        Discard => "حذف نهائي",
    };
    let head = if screen == Home {
        row(vec![
            ib("menu", "settings", "القائمة"),
            icon("printer_id", 33, 33, 0).fill(0x23252e, 8, 0),
            xspace(8),
            label("مستمسكاتي", 22, true).fit().color(ink).flex(),
            pill("swatch_book", "التصميم", primary, surface, "studio", 36)
                .size(96, 36)
                .fill(surface, 24, 4)
                .border(line_color),
            ib("archive", "archive", "الأرشيف"),
        ])
        .size(-1, 70)
        .fill(bg, 0, 5)
    } else {
        let mut header = vec![
            ib("arrow_right", "back", "رجوع"),
            title(heading).flex().fit(),
        ];
        if screen == Book {
            header.push(ib("square_pen", "rename", "تسمية المستند"));
        }
        row(header).fill(bg, 0, 5).size(-1, 59)
    };
    match screen {
        Home => {
            let star = if lux { 0xffe3b6 } else { WHITE };
            let sources = row(vec![
                pill(
                    "camera",
                    "الكاميرا",
                    0x112858,
                    if lux { 0xffdc9f } else { WHITE },
                    "new:camera",
                    44,
                )
                .flex(),
                pill("images", "المعرض", WHITE, 0xffffff, "new:gallery", 44)
                    .opacity(29)
                    .border(0xb2c3e1)
                    .flex(),
            ]);
            let emblem = icon(
                [
                    "card0", "card1", "card2", "card3", "card4", "card5", "card6", "card7",
                ][tone],
                if pro { 112 } else { 118 },
                if pro { 83 } else { 116 },
                0,
            );
            let intro = col(vec![
                label("مسح مستمسك", 24, true).color(star).fit().size(-1, 37),
                row(vec![
                    icon("shield_check", 16, 16, WHITE),
                    xspace(5),
                    label("معالجة آمنة على هاتفك", 13, false)
                        .color(WHITE)
                        .fit()
                        .flex(),
                ])
                .size(-1, 25),
            ])
            .mid();
            let scene = if pro {
                col(vec![row(vec![intro.flex(), emblem]).size(-1, 84), sources]).fill(0, 0, 10)
            } else {
                row(vec![col(vec![intro, space(9), sources]).flex(), emblem]).fill(0, 0, 12)
            };
            let mut hero = vec![icon(
                ["gradient_jade", "grid_blue", "gradient_gold"][l.theme],
                -1,
                -1,
                0,
            )
            .art()];
            if !pro {
                hero.push(icon(if lux { "pattern2" } else { "pattern0" }, -1, -1, 0).art());
            }
            if l.accent.is_some() {
                hero.push(col(vec![]).size(-1, -1).fill(accent, 0, 0).opacity(147));
            }
            hero.push(scene.size(-1, -2));
            v.push(
                layer(hero)
                    .size(-1, [160, 152, 166][l.theme])
                    .fill(brand, radius, 0)
                    .shadow(4)
                    .gap(3),
            );
            v.push(space(8));
            let options = [
                ("layers_2", "عدة بطاقات", "batch"),
                ("arrow_up_down", "الترتيب", "order"),
                (
                    "zap",
                    if l.quick {
                        "سريع مفعّل"
                    } else {
                        "مسح سريع"
                    },
                    "quick",
                ),
                ("sliders_horizontal", "إعداد الورق", "paper_options"),
            ];
            if pro {
                for line in options.chunks(2) {
                    v.push(row(line
                        .iter()
                        .map(|&(name, s, act)| {
                            let on = act == "quick" && l.quick;
                            row(vec![
                                icon(name, 21, 21, primary),
                                xspace(8),
                                label(s, 13, true)
                                    .color(if on { primary } else { ink })
                                    .size(-2, -2),
                            ])
                            .mid()
                            .fill(if on { soft } else { surface }, 10, 2)
                            .border(line_color)
                            .gap(3)
                            .act(act)
                            .flex()
                            .size(-1, 43)
                        })
                        .collect()));
                }
            } else {
                v.push(
                    row(options
                        .iter()
                        .map(|&(name, s, act)| {
                            col(vec![
                                icon(name, -1, 27, primary),
                                space(5),
                                label(s, 12, true).color(ink).mid().fit(),
                            ])
                            .mid()
                            .flex()
                            .act(act)
                            .gap(1)
                        })
                        .collect())
                    .fill(surface, 18, 10)
                    .gap(3),
                );
            }
            let docs: Vec<_> = l.docs.iter().filter(|d| !d.trash).collect();
            if docs.is_empty() {
                v.extend([
                    space(39),
                    icon("scan_text", -1, 54, primary),
                    space(12),
                    title("ابدأ بمستمسكك الأول").mid(),
                    space(7),
                    label("صوّر المستمسك أو اختر صورة من المعرض.", 14, false)
                        .color(sub)
                        .mid(),
                    space(13),
                ]);
                v.push(
                    row(vec![pill(
                        "image",
                        "تجربة النماذج",
                        ink,
                        fill,
                        "democards",
                        47,
                    )
                    .border(line_color)
                    .size(148, 47)])
                    .mid(),
                );
                v.push(
                    row(vec![flat(
                        "info",
                        concat!("مستمسكاتي  ·  Rust ", env!("CARGO_PKG_VERSION")),
                        sub,
                        "about",
                    )
                    .size(183, 40)])
                    .mid()
                    .gap(4),
                );
                v.push(
                    row(vec![flat(
                        "file_stack",
                        "عقد أو مستند رسمي",
                        primary,
                        "kind:8",
                    )
                    .size(182, 42)])
                    .mid(),
                );
            } else {
                let all = docs.iter().all(|d| d.selected);
                v.push(
                    row(vec![
                        label("قائمة الطباعة", 19, true).color(ink).size(-2, -2),
                        label(docs.len().to_string(), 12, true)
                            .color(primary)
                            .mid()
                            .fill(soft, 7, 3)
                            .gap(6)
                            .size(26, 26),
                        xspace(0).flex(),
                        ib("search", "organizer", "بحث ومجلدات").color(primary),
                        label(
                            if all {
                                "إلغاء التحديد"
                            } else {
                                "تحديد الكل"
                            },
                            13,
                            true,
                        )
                        .color(primary)
                        .mid()
                        .act("selectall")
                        .size(93, 42),
                    ])
                    .gap(3),
                );
                for d in &docs {
                    let open = format!("book:{}", d.id);
                    let mut info = vec![
                        icon(
                            if d.selected { "check" } else { "plus" },
                            22,
                            22,
                            if d.selected {
                                if dark {
                                    bg
                                } else {
                                    WHITE
                                }
                            } else {
                                primary
                            },
                        )
                        .fill(
                            if d.selected {
                                if dark {
                                    primary
                                } else {
                                    accent
                                }
                            } else {
                                soft
                            },
                            7,
                            3,
                        )
                        .act(format!("select:{}", d.id))
                        .desc("تحديد المستمسك"),
                        xspace(7),
                        label(&d.name, 16, true)
                            .color(ink)
                            .fit()
                            .size(-1, 37)
                            .flex()
                            .act(&open),
                    ];
                    if l.demos.contains(&d.id) {
                        info.push(
                            label("نموذج", 11, true)
                                .color(sub)
                                .mid()
                                .size(40, 23)
                                .fill(fill, 6, 2)
                                .gap(2),
                        );
                    }
                    if !d.pages.is_empty() {
                        let q = grade(d);
                        let c = if q < 65 {
                            if dark {
                                0xffbd62
                            } else {
                                0xa66100
                            }
                        } else if q >= 86 {
                            if dark {
                                0x6fe2bf
                            } else {
                                0x10806a
                            }
                        } else {
                            primary
                        };
                        info.push(
                            row(vec![
                                icon("signal", 14, 14, c),
                                label(format!("{q}٪"), 11, true).color(c).gap(2),
                            ])
                            .mid()
                            .size(54, 24)
                            .fill(if dark { soft } else { 0xf3f6fb }, 7, 1)
                            .act(format!("quality:{}", d.id)),
                        );
                    }
                    info.push(
                        icon("ellipsis", 32, 34, sub)
                            .fill(0, 0, 6)
                            .act(&open)
                            .desc("خيارات المستمسك"),
                    );
                    let mut thumbs = vec![];
                    let card_doc = is_card(d.kind);
                    for j in 0..if card_doc { 2 } else { d.pages.len().min(3) } {
                        if let Some(page) = d.pages.get(j) {
                            let text = if card_doc {
                                if j == 0 {
                                    "الوجه الأمامي".into()
                                } else {
                                    "الوجه الخلفي".into()
                                }
                            } else {
                                format!("صفحة {}", j + 1)
                            };
                            let overlay = row(vec![
                                icon("square_pen", 13, 13, WHITE),
                                xspace(4),
                                label(&text, 10, false).color(WHITE),
                            ])
                            .mid()
                            .size(if card_doc { 87 } else { 65 }, 23)
                            .at(0x55)
                            .gap(5)
                            .fill(0x030814, 6, 2)
                            .opacity(188);
                            thumbs.push(
                                layer(vec![
                                    if card_doc {
                                        photo(format!("thumb-{}.jpg", page.id), -1).art()
                                    } else {
                                        photo(format!("thumb-{}.jpg", page.id), -1)
                                    },
                                    overlay,
                                ])
                                .fill(fill, 11, 0)
                                .flex()
                                .size(-1, if card_doc { 102 } else { 123 })
                                .gap(4)
                                .act(format!("quickedit:{},{}", d.id, j))
                                .desc(&text),
                            );
                        } else {
                            thumbs.push(
                                col(vec![
                                    icon("image_plus", -1, 23, primary),
                                    space(6),
                                    label(
                                        if j == 1 {
                                            "أضف الوجه الخلفي"
                                        } else {
                                            "أضف الوجه الأمامي"
                                        },
                                        13,
                                        true,
                                    )
                                    .color(primary)
                                    .mid()
                                    .fit(),
                                ])
                                .mid()
                                .fill(soft, 11, 4)
                                .size(-1, 102)
                                .flex()
                                .gap(4)
                                .act(&open),
                            );
                        }
                    }
                    let mut content = vec![row(info), space(3), row(thumbs)];
                    if !card_doc {
                        content.push(flat(
                            "file_stack",
                            &format!("ترتيب الصفحات  ·  {}", d.pages.len()),
                            primary,
                            &open,
                        ));
                    }
                    let mut block = vec![];
                    if d.selected {
                        block.push(col(vec![]).size(3, -1).fill(primary, 0, 0));
                    }
                    block.push(col(content).fill(0, 0, 9).flex());
                    v.push(
                        row(block)
                            .gap(3)
                            .fill(surface, radius, 0)
                            .border(line_color)
                            .shadow(2),
                    );
                    v.push(space(6));
                }
                v.push(
                    flat("plus", "إضافة مستمسك", primary, "new")
                        .border(if dark { line_color } else { 0xb2c1d4 })
                        .fill(0, 12, 2)
                        .gap(3),
                );
                if docs.iter().any(|x| l.demos.contains(&x.id)) {
                    v.push(flat(
                        "trash_2",
                        "إزالة النماذج التجريبية",
                        primary,
                        "removedemos",
                    ));
                }
                v.push(flat("file_stack", "عقد أو مستند رسمي", primary, "kind:8"));
                v.push(flat("trash_2", "مسح جميع المستندات", sub, "clearall"));
                foot.push(
                    pill("eye", "معاينة", ink, fill, "preview", 50)
                        .border(line_color)
                        .flex(),
                );
                foot.push(
                    pill(
                        "printer",
                        "طباعة",
                        if dark { bg } else { WHITE },
                        if dark { primary } else { accent },
                        "directprint",
                        50,
                    )
                    .flex(),
                );
                foot.push(
                    icon("file_down", 50, 50, ink)
                        .fill(fill, 14, 13)
                        .gap(3)
                        .border(line_color)
                        .act("directsave")
                        .desc("حفظ PDF"),
                );
            }
        }
        Kind => {
            let icons = [
                "id_card",
                "house",
                "book_open",
                "grid_2x2",
                "contact",
                "credit_card",
                "car",
                "scan_face",
                "file_text",
            ];
            v.push(pill(
                "sparkles",
                "اقتراح النوع تلقائيًا",
                primary,
                soft,
                "auto",
                53,
            ));
            v.push(hint("أو حدّد نوع المستمسك").gap(9));
            for j in 0..3 {
                v.push(row((3 * j..3 * j + 3)
                    .map(|i| {
                        col(vec![
                            icon(
                                icons[i],
                                -1,
                                26,
                                [primary, if dark { 0xf7bf78 } else { 0x934906 }, 0x8b92f4][i % 3],
                            ),
                            space(10),
                            label(
                                if i == 8 {
                                    "مستند رسمي"
                                } else {
                                    KINDS[i]
                                },
                                13,
                                true,
                            )
                            .mid()
                            .fit()
                            .color(ink),
                        ])
                        .mid()
                        .fill(fill, 14, 5)
                        .border(line_color)
                        .size(-1, 100)
                        .act(format!("kind:{i}"))
                        .gap(4)
                        .flex()
                    })
                    .collect()));
            }
            v.push(
                pill(
                    "layers",
                    "استخراج عدة بطاقات من صورة",
                    ink,
                    fill,
                    "split",
                    49,
                )
                .border(line_color),
            );
        }
        Design => {
            for (i, (name, caption, art)) in [
                ("عصري", "يشم هادئ ومساحات مريحة", "gradient_jade"),
                ("احترافي", "أدوات مباشرة وشبكة دقيقة", "grid_blue"),
                ("فاخر", "كحلي وذهبي وتفاصيل ناعمة", "gradient_gold"),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = i == l.theme;
                v.push(
                    row(vec![
                        col(vec![
                            icon(art, 56, 25, 0).art().fill(WHITE, 6, 0),
                            space(3),
                            row(vec![
                                col(vec![])
                                    .fill([0xb8dcd8, 0xb3c1ff, 0xf6d59f][i], 3, 1)
                                    .size(26, 12),
                                xspace(4),
                                col(vec![])
                                    .fill([0xb8dcd8, 0xb3c1ff, 0xf6d59f][i], 3, 1)
                                    .size(26, 12),
                            ]),
                        ])
                        .fill(WHITE, 10, 5)
                        .size(66, 51),
                        xspace(10),
                        col(vec![label(name, 16, true).color(ink), hint(caption).fit()]).flex(),
                        icon(
                            if selected {
                                "circle_check"
                            } else {
                                "chevron_left"
                            },
                            23,
                            23,
                            if selected { primary } else { ink },
                        ),
                    ])
                    .act(format!("theme:{i}"))
                    .gap(4)
                    .fill(if selected { soft } else { fill }, 16, 10)
                    .border(if selected { primary } else { fill }),
                );
            }
            for (icon_id, name, action) in [
                ("moon", "الوضع الليلي · AMOLED", "night"),
                ("palette", "الألوان والخط والحماية", "settings"),
                ("info", "عن مستمسكاتي ومحرك المسح", "about"),
            ] {
                let mut items = vec![
                    icon(icon_id, 38, 38, primary).fill(soft, 12, 9),
                    xspace(10),
                    label(name, 15, true).color(ink).fit().flex(),
                ];
                if action == "night" {
                    items.push(
                        row(if dark {
                            vec![
                                xspace(1).flex(),
                                col(vec![]).size(20, 20).fill(WHITE, 20, 0),
                            ]
                        } else {
                            vec![col(vec![]).size(20, 20).fill(sub, 20, 0), xspace(1).flex()]
                        })
                        .fill(if dark { accent } else { 0xdfe3ed }, 20, 4)
                        .size(53, 29),
                    );
                }
                v.push(row(items).size(-1, 54).act(action).gap(1));
            }
            v.push(pill("check", "تم", WHITE, accent, "back", 49));
        }
        Order => {
            v.push(hint("اسحب المقبض أو استخدم الأسهم. الأول أعلى الورقة.").gap(6));
            let docs: Vec<_> = l.docs.iter().filter(|d| !d.trash).collect();
            if docs.is_empty() {
                v.push(title("قائمة الطباعة فارغة").mid().gap(16));
            }
            for (i, d) in docs.iter().enumerate() {
                let mut items = vec![
                    ib("grip_vertical", &format!("drag:{i}"), "اسحب لتغيير الترتيب"),
                    xspace(7),
                    label(&d.name, 15, true).color(ink).flex(),
                ];
                if i > 0 {
                    items.push(ib("arrow_up", &format!("docup:{i}"), "تحريك للأعلى"));
                }
                if i + 1 < docs.len() {
                    items.push(ib("arrow_down", &format!("docdown:{i}"), "تحريك للأسفل"));
                }
                v.push(row(items).id(90000 + i as i32).fill(fill, 13, 8).gap(4));
            }
            v.push(main("حفظ الترتيب", "back"));
        }
        Batch => {
            v.push(
                hint("اختر طريقة إضافة المستمسكات. يمكنك مراجعة الحواف والنتائج قبل الطباعة.")
                    .gap(8),
            );
            v.push(pill(
                "images",
                "عدة صور من المعرض",
                primary,
                soft,
                "new:batch",
                57,
            ));
            v.push(pill(
                "layers",
                "استخراج عدة بطاقات من صورة",
                primary,
                soft,
                "split",
                57,
            ));
            v.push(pill(
                "file_stack",
                "عقد أو مستند رسمي",
                WHITE,
                accent,
                "kind:8",
                57,
            ));
        }
        Paper => {
            v.push(pill(
                "layers_2",
                "قوالب الطباعة والتوزيع",
                primary,
                soft,
                "profiles",
                50,
            ));
            v.push(title("قياس الورق").gap(7));
            v.push(paper());
            v.push(hint("المسافة بين البطاقات").gap(6));
            v.push(row(vec![
                btn("−", "gap:0").size(46, 48),
                title(&format!("{} مم", l.spacing())).mid().flex(),
                btn("＋", "gap:1").size(46, 48),
            ]));
            v.push(pill(
                if l.marks { "circle_check" } else { "crop" },
                if l.marks {
                    "علامات القص مفعّلة"
                } else {
                    "إضافة علامات القص"
                },
                primary,
                soft,
                "marks",
                47,
            ));
            v.push(pill(
                "ruler",
                "طباعة مسطرة 100 مم ومعايرتها",
                primary,
                soft,
                "ruler",
                48,
            ));
            v.push(
                hint("القياس الطبيعي للبطاقة 85.60 × 53.98 مم. اختر 100٪ في إعدادات الطابعة.")
                    .gap(7),
            );
            v.push(row(vec![
                btn("−", "calibrate:0").size(46, 48),
                title(&format!("{}٪", l.scale_points() as f32 / 100.))
                    .mid()
                    .flex(),
                btn("＋", "calibrate:1").size(46, 48),
            ]));
            v.push(main("تم", "back"));
        }
        Quality => {
            let d = l.doc(a.quality_id)?;
            v.push(title(&d.name).gap(6));
            for (j, p) in d.pages.iter().enumerate() {
                v.push(
                    row(vec![
                        photo(format!("thumb-{}.jpg", p.id), 74).size(99, 74),
                        xspace(12),
                        col(vec![
                            label(format!("صفحة {}", j + 1), 15, true).color(ink),
                            hint(&format!(
                                "وضوح {}٪  ·  إضاءة {}٪",
                                p.quality.detail,
                                p.quality.light as u32 * 100 / 255
                            )),
                            hint(if p.at_frame_edge() {
                                "تحقق من الأطراف القريبة من إطار الصورة"
                            } else if p.quality.detail < 13 {
                                "راجع حدة الصورة"
                            } else {
                                "تأكد من وضوح الأرقام والأختام"
                            }),
                        ])
                        .flex(),
                    ])
                    .fill(fill, 14, 9)
                    .gap(4),
                );
            }
            v.push(hint("القياسات تقديرية.").mid().gap(5));
            v.push(main("تم", "back"));
        }
        About => {
            v.push(icon("printer_id", -1, 70, 0));
            v.push(
                title(concat!("مستمسكاتي  ·  Rust ", env!("CARGO_PKG_VERSION")))
                    .mid()
                    .gap(8),
            );
            v.push(hint("تُعالج الصور محليًا. يستخدم كاشف الحواف أوزان نموذج الإصدار الرابع لتقييم الحدود. راجع القص قبل الحفظ.").gap(10));
            v.push(main("تم", "back"));
        }
        ConfirmClear => {
            v.push(hint("ستنقل المستمسكات إلى السلة. تبقى ملفات PDF المحفوظة في الأرشيف.").gap(7));
            v.push(alert("نقل إلى السلة", "clearconfirmed"));
            v.push(btn("إلغاء", "back"));
        }
        Organizer => {
            v.push(card(vec![
                hint("ابحث بالاسم أو النوع أو اسم المجلد"),
                row(vec![
                    E::new(Input(a.query.clone(), false))
                        .color(ink)
                        .fill(fill, 12, 9)
                        .flex()
                        .size(-1, 49),
                    xspace(6),
                    ib("search", "search", "بحث")
                        .fill(soft, 13, 10)
                        .color(primary),
                ]),
                flat(
                    "star",
                    if a.favorites {
                        "عرض الكل"
                    } else {
                        "المفضلة فقط"
                    },
                    primary,
                    "favorites",
                ),
            ]));
            v.push(btn(
                if l.grid {
                    "عرض قائمة"
                } else {
                    "عرض شبكة"
                },
                "grid",
            ));
            let needle = a.query.to_lowercase();
            let mut docs: Vec<_> = l
                .docs
                .iter()
                .filter(|d| {
                    !d.trash
                        && (!a.favorites || d.favorite)
                        && format!("{} {} {}", d.folder, d.name, KINDS[d.kind])
                            .to_lowercase()
                            .contains(&needle)
                })
                .collect();
            docs.sort_by(|a, b| {
                a.folder
                    .cmp(&b.folder)
                    .then(b.favorite.cmp(&a.favorite))
                    .then(a.id.cmp(&b.id))
            });
            if docs.is_empty() {
                v.push(hint("لا توجد مستمسكات مطابقة").mid().gap(26));
            }
            if l.grid {
                for pair in docs.chunks(2) {
                    let mut tiles = vec![];
                    for d in pair {
                        let mut tile = vec![];
                        if let Some(p) = d.pages.first() {
                            tile.push(photo(format!("thumb-{}.jpg", p.id), 106));
                        }
                        tile.push(row(vec![
                            label(&d.name, 14, true).color(ink).fit().flex(),
                            ib("star", &format!("favorite:{}", d.id), "تبديل المفضلة")
                                .color(if d.favorite { 0xd09425 } else { sub }),
                        ]));
                        tile.push(
                            hint(&format!(
                                "{} · {} صور",
                                if d.folder.is_empty() {
                                    KINDS[d.kind]
                                } else {
                                    &d.folder
                                },
                                d.pages.len()
                            ))
                            .fit(),
                        );
                        tiles.push(
                            col(tile)
                                .fill(surface, 14, 8)
                                .gap(4)
                                .flex()
                                .act(format!("book:{}", d.id)),
                        );
                    }
                    if tiles.len() == 1 {
                        tiles.push(space(1).flex());
                    }
                    v.push(row(tiles));
                }
            } else {
                let mut group = None;
                for d in docs {
                    if group != Some(&d.folder) {
                        v.push(
                            row(vec![
                                icon("folder_open", 20, 20, primary),
                                xspace(6),
                                label(
                                    if d.folder.is_empty() {
                                        "دون مجلد"
                                    } else {
                                        &d.folder
                                    },
                                    14,
                                    true,
                                )
                                .fit()
                                .color(ink)
                                .flex(),
                            ])
                            .gap(9),
                        );
                        group = Some(&d.folder);
                    }
                    let mut items = vec![];
                    if let Some(p) = d.pages.first() {
                        items.push(photo(format!("thumb-{}.jpg", p.id), 55).size(71, 55));
                    }
                    items.extend([
                        xspace(8),
                        col(vec![
                            label(&d.name, 15, true).fit().color(ink),
                            hint(&format!("{}  ·  {} صور", KINDS[d.kind], d.pages.len())).fit(),
                        ])
                        .flex(),
                        ib("star", &format!("favorite:{}", d.id), "تبديل المفضلة")
                            .color(if d.favorite { 0xd09425 } else { sub }),
                    ]);
                    v.push(
                        row(items)
                            .fill(surface, 15, 9)
                            .gap(3)
                            .act(format!("book:{}", d.id)),
                    );
                }
            }
        }
        Category => {
            for (k, name) in KINDS.iter().enumerate() {
                v.push(pill(
                    if k == a.current()?.kind {
                        "circle_check"
                    } else {
                        "file_text"
                    },
                    name,
                    primary,
                    if k == a.current()?.kind {
                        soft
                    } else {
                        surface
                    },
                    &format!("change_kind:{k}"),
                    52,
                ));
            }
        }
        Folder => {
            v.push(card(vec![
                hint("أدخل اسم المجلد أو اتركه فارغًا لإزالة التصنيف."),
                E::new(Input(a.current()?.folder.clone(), false))
                    .color(ink)
                    .fill(fill, 12, 10)
                    .gap(6),
                main("حفظ المجلد", "filed"),
            ]));
        }
        Book => {
            let d = a.current()?;
            let card_mode = is_card(d.kind);
            let multiple = d.pages.len() > 1;
            let mut panel = vec![row(vec![
                icon(
                    if card_mode { "id_card" } else { "file_stack" },
                    44,
                    44,
                    primary,
                )
                .fill(soft, 13, 9),
                xspace(12),
                col(vec![
                    title(&d.name).fit(),
                    hint(if card_mode {
                        "الأمامي والخلفي"
                    } else {
                        "ملف PDF واحد · كل صورة في صفحة"
                    }),
                ])
                .flex(),
                label(d.pages.len().to_string(), 16, true)
                    .color(primary)
                    .fill(soft, 10, 4)
                    .size(36, 36)
                    .mid(),
            ])];
            panel.push(space(12));
            panel.push(row(vec![
                pill(
                    "camera",
                    if d.pages.is_empty() {
                        "التقاط صورة"
                    } else if card_mode && d.pages.len() == 1 {
                        "تصوير الخلف"
                    } else {
                        "تصوير صفحة"
                    },
                    WHITE,
                    accent,
                    "camera",
                    50,
                )
                .flex(),
                pill("images", "من المعرض", primary, soft, "gallery", 50).flex(),
            ]));
            if !d.pages.is_empty() {
                panel.push(row(vec![
                    flat(
                        "folder_open",
                        if d.folder.is_empty() {
                            "المجلد"
                        } else {
                            "نقل"
                        },
                        primary,
                        "folder",
                    )
                    .flex(),
                    flat("layers", "النوع", primary, "category").flex(),
                    ib("star", &format!("favorite:{}", d.id), "تبديل المفضلة")
                        .color(if d.favorite { 0xd09425 } else { sub }),
                    if card_mode && multiple {
                        ib("arrow_up_down", "flip", "تبديل الوجهين")
                    } else {
                        ib(
                            "clipboard_check",
                            &format!("quality:{}", d.id),
                            "فحص المستند",
                        )
                    },
                ]));
                if card_mode {
                    let [w, h] = d.size.unwrap_or([85.6, 53.98]);
                    panel.push(pill(
                        "ruler",
                        &format!("قياس البطاقة  ·  {w} × {h} مم"),
                        primary,
                        soft,
                        "dimensions",
                        44,
                    ));
                }
                if !d.folder.is_empty() {
                    panel.push(hint(&d.folder).fit().mid());
                }
            }
            v.push(card(panel).border(line_color));
            if d.pages.is_empty() {
                v.extend([
                    space(57),
                    icon(if card_mode { "id_card" } else { "files" }, -1, 67, primary),
                    space(19),
                    title(if card_mode {
                        "أضف الوجه الأمامي"
                    } else {
                        "أضف الصفحة الأولى"
                    })
                    .mid(),
                    hint(if d.kind == 8 {
                        "يمكنك اختيار عدة صور ومراجعة حدود كل صفحة."
                    } else {
                        "يمكن اختيار عدة صور دفعة واحدة من المعرض."
                    })
                    .mid()
                    .gap(10),
                    space(12),
                ]);
                if d.kind == 8 {
                    v.push(
                        pill(
                            "book_copy",
                            "تجربة ثلاث صفحات نموذجية",
                            primary,
                            surface,
                            "samples",
                            53,
                        )
                        .border(line_color),
                    );
                }
            } else {
                v.push(
                    row(vec![
                        title(if card_mode {
                            "الأوجه"
                        } else {
                            "الصفحات"
                        })
                        .flex(),
                        icon("arrow_up_down", 17, 17, sub),
                        xspace(6),
                        hint(if multiple {
                            "اسحب المقبض أو استخدم الأسهم"
                        } else {
                            "أضف صورة أخرى لترتيبها"
                        }),
                    ])
                    .gap(9),
                );
            }
            for (i, p) in d.pages.iter().enumerate() {
                let edit = format!("edit:{i}");
                let mut buttons =
                    vec![pill("wand_sparkles", "قص وتحسين", primary, soft, &edit, 43).flex()];
                if i > 0 {
                    buttons.push(ib("arrow_up", &format!("up:{i}"), "تحريك الصفحة للأعلى"));
                }
                if i + 1 < d.pages.len() {
                    buttons.push(ib("arrow_down", &format!("down:{i}"), "تحريك الصفحة للأسفل"));
                }
                let detail = if d.pages[..i]
                    .iter()
                    .any(|q| q.quality.hash == p.quality.hash)
                {
                    "تحقق من التكرار"
                } else if p.at_frame_edge() {
                    "راجع الأطراف عند حدود الصورة"
                } else if p.crop == crate::geometry::FULL && d.kind == 8 {
                    "الصورة كاملة · راجع الحواف"
                } else if p.quality.detail < 10 {
                    "راجع الوضوح"
                } else if p.quality.light < 80 {
                    "إضاءة ضعيفة"
                } else {
                    PRESETS[p.adjust.mode as usize].0
                };
                let heading = if card_mode && i < 2 {
                    ["الوجه الأمامي", "الوجه الخلفي"][i].to_owned()
                } else {
                    format!("الصفحة {}", i + 1)
                };
                let content = col(vec![
                    row(vec![
                        ib("grip_vertical", &format!("drag:{i}"), "اسحب لتغيير الترتيب"),
                        label(heading, 16, true).fit().color(ink).flex(),
                        ib("images", &format!("swap_photo:{i}"), "استبدال الصورة"),
                        ib("trash_2", &format!("delete:{i}"), "حذف الصفحة").color(danger),
                    ]),
                    row(vec![
                        icon("scan_eye", 16, 16, sub),
                        xspace(5),
                        hint(detail).fit().flex(),
                    ]),
                    space(12),
                    row(buttons),
                ])
                .flex();
                v.push(
                    row(vec![
                        photo(format!("thumb-{}.jpg", p.id), 119)
                            .size(93, 119)
                            .fill(fill, 10, 2)
                            .act(&edit)
                            .desc("فتح الصفحة"),
                        xspace(13),
                        content,
                    ])
                    .id(90000 + i as i32)
                    .fill(surface, 17, 11)
                    .border(line_color)
                    .shadow(1)
                    .gap(4),
                );
            }
            if !d.pages.is_empty() {
                v.push(card(vec![
                    row(vec![
                        hint("عدد النسخ").flex(),
                        btn("−", "copies:0").size(46, 46),
                        title(&d.copies.to_string()).gap(8),
                        btn("＋", "copies:1").size(46, 46),
                    ]),
                    flat("trash_2", "نقل المستند إلى السلة", danger, "trash"),
                ]));
                foot.push(
                    pill("file_down", "معاينة وحفظ PDF", WHITE, accent, "preview", 52).flex(),
                );
                foot.push(
                    ib("camera", "camera", "إضافة صورة")
                        .size(52, 52)
                        .fill(soft, 14, 13)
                        .gap(3)
                        .color(primary),
                );
            }
        }
        Filters => {
            let active = a.page()?.adjust.mode as usize;
            let groups: [(&str, &[usize]); 4] = [
                ("الورق والظلال", &[13, 15, 12, 2, 7, 14]),
                ("التواقيع والأختام", &[16, 11, 3]),
                ("البطاقات والصور", &[17, 10, 8, 9, 1, 6]),
                ("الدرجات الأصلية والرمادية", &[0, 4, 5]),
            ];
            for (name, choices) in groups {
                v.push(title(name).gap(7));
                for line in choices.chunks(3) {
                    v.push(row(line
                        .iter()
                        .map(|&i| {
                            let on = active == i;
                            col(vec![
                                photo(format!("look{i}.jpg"), 104).fill(fill, 10, 2),
                                label(PRESETS[i].0, 13, true)
                                    .fit()
                                    .mid()
                                    .size(-1, 30)
                                    .color(if on { primary } else { ink }),
                            ])
                            .gap(3)
                            .flex()
                            .fill(if on { soft } else { surface }, 14, 5)
                            .border(if on { primary } else { line_color })
                            .act(format!("choose:{i}"))
                        })
                        .collect()));
                }
            }
        }
        Edit | Mask | Crop => {
            let d = a.current()?;
            let p = a.page()?;
            let face = if is_card(d.kind) && a.index < 2 {
                ["الوجه الأمامي", "الوجه الخلفي"][a.index].into()
            } else {
                format!("صفحة {} من {}", a.index + 1, d.pages.len())
            };
            let mut header = vec![
                ib("arrow_right", "back", "رجوع"),
                col(vec![
                    label(heading, 18, true).color(ink).fit().size(-1, 27),
                    label(format!("{} · {face}", d.name), 12, false)
                        .color(sub)
                        .fit()
                        .size(-1, 18),
                ])
                .flex(),
            ];
            let undo = || {
                ib("undo_2", "undo", "تراجع").color(if a.history.is_empty() {
                    sub
                } else {
                    primary
                })
            };
            let redo = || {
                ib("redo_2", "redo", "إعادة").color(if a.redo.is_empty() { sub } else { primary })
            };
            if screen == Edit && a.zoom {
                header.push(hint("حرّك بإصبعين للتقريب").fit().size(137, 36));
            } else if screen == Edit {
                if d.kind == 8 && d.pages.len() > 1 {
                    header.push(
                        ib("check_check", "applyall", "تطبيق التحسين على كل الصفحات")
                            .color(primary),
                    );
                }
                header.push(
                    pill(
                        "square_split_horizontal",
                        "مقارنة",
                        primary,
                        if a.compare { soft } else { fill },
                        "compare",
                        40,
                    )
                    .size(89, 40)
                    .fill(if a.compare { soft } else { fill }, 22, 2),
                );
            } else {
                if screen == Crop {
                    header.extend([
                        ib("focus", "snap", "التصاق بالحواف")
                            .id(7703)
                            .color(if a.snap { primary } else { sub })
                            .fill(soft, 22, 10),
                        ib("zoom_in", "cropzoom", "تكبير الصورة"),
                        undo().id(7701),
                        redo().id(7702),
                    ]);
                } else {
                    header.extend([ib("rotate_cw", "rotate", "تدوير"), undo(), redo()]);
                }
            }
            let mut body = vec![row(header).fill(bg, 0, 4).size(-1, 59)];
            if screen == Crop && l.has_similar(p) {
                body.push(
                    hint("توجد صورة مشابهة في المكتبة. راجعها قبل الحفظ.")
                        .mid()
                        .fit()
                        .size(-1, 26),
                );
            }
            let mut im = photo("preview.jpg", -1).id(7600);
            let mut stage = if dark {
                vec![]
            } else {
                vec![icon("dots", -1, -1, 0).art()]
            };
            if screen == Edit && a.compare && !a.zoom {
                im = im.act("wipe").desc("اسحب لمقارنة الصورتين");
            }
            if screen == Edit && a.zoom {
                im = im.act("magnify").desc("حرّك الصورة أو قرّب بإصبعين");
            }
            if screen != Edit {
                im.touch = true;
                im = im
                    .act(if screen == Mask {
                        "maskpoint"
                    } else {
                        "corner"
                    })
                    .desc(heading);
            }
            stage.push(im.gap(if screen == Crop { 0 } else { 9 }));
            if screen != Edit && a.zoom {
                stage.push(
                    label("دقة عالية", 12, true)
                        .mid()
                        .color(WHITE)
                        .size(82, 29)
                        .at(53)
                        .fill(0x242930, 15, 3)
                        .gap(9),
                );
            }
            if screen == Edit && a.compare && !a.zoom {
                for (text, at) in [("قبل", 51), ("بعد", 53)] {
                    stage.push(
                        label(text, 12, false)
                            .mid()
                            .color(WHITE)
                            .size(39, 26)
                            .at(at)
                            .fill(0x121418, 14, 2)
                            .opacity(224)
                            .gap(14),
                    );
                }
            }
            if screen == Edit && !a.zoom {
                stage.push(
                    pill("palette", "كل الفلاتر", primary, soft, "looks", 40)
                        .size(114, 40)
                        .at(85)
                        .gap(9),
                );
            }
            if screen != Crop {
                stage.push(
                    ib(
                        if a.zoom { "minimize" } else { "maximize" },
                        "zoom",
                        "تكبير الصورة",
                    )
                    .fill(soft, 25, 12)
                    .at(83)
                    .gap(9),
                );
            }
            body.push(
                layer(stage)
                    .fill(if dark { bg } else { 0xe6edf4 }, 21, 0)
                    .gap(6)
                    .flex(),
            );
            let tile = |id, text: &str, action: &str, active| {
                let c = if active { primary } else { sub };
                col(vec![
                    icon(id, -1, 23, c),
                    space(5),
                    label(text, 12, false).fit().mid().color(c),
                ])
                .mid()
                .size(-1, 61)
                .fill(
                    if active {
                        if dark {
                            soft
                        } else {
                            0xcedbf3
                        }
                    } else {
                        surface
                    },
                    14,
                    3,
                )
                .act(action)
                .gap(3)
                .flex()
            };
            let mut bottom = vec![];
            if screen == Edit {
                if !a.zoom {
                    let looks = [
                        0usize,
                        crate::enhance::RECEIVED,
                        12,
                        2,
                        crate::enhance::V4,
                        crate::enhance::CLEAN,
                        crate::enhance::PEN,
                        crate::enhance::CARD_HD,
                        1,
                        3,
                        4,
                        5,
                        6,
                        7,
                        8,
                        9,
                        10,
                        11,
                    ]
                    .into_iter()
                    .map(|i| {
                        let (name, _) = &PRESETS[i];
                        let on = p.adjust.mode as usize == i;
                        col(vec![
                            photo(format!("look{i}.jpg"), 37)
                                .id(7610 + i as i32)
                                .fill(surface, 11, 3)
                                .border(if on { primary } else { line_color }),
                            space(3),
                            label(*name, 11, false)
                                .id(7630 + i as i32)
                                .mid()
                                .fit()
                                .color(if on { primary } else { sub })
                                .size(-1, 18),
                        ])
                        .mid()
                        .size(49, 60)
                        .gap(3)
                        .act(format!("preset:{i}"))
                    })
                    .collect();
                    body.push(E::new(Rail).id(7690).add(vec![row(looks)]).size(-1, 66));
                    let items = [
                        ("contrast", "الظلال"),
                        ("scan_text", "النص"),
                        ("focus", "الوضوح"),
                        ("brush", "التنقية"),
                        ("palette", "الألوان"),
                        ("sun_medium", "الإضاءة"),
                    ];
                    body.push(row([1, 0, 5, 3, 4, 2]
                        .into_iter()
                        .map(|i| {
                            tile(
                                items[i].0,
                                items[i].1,
                                &format!("tool:{i}"),
                                a.selector == i,
                            )
                            .id(7650 + i as i32)
                        })
                        .collect()));
                    let i = a.selector;
                    let k = p.adjust.values[i];
                    body.push(
                        row(vec![
                            label(LABELS[i], 13, true)
                                .id(7603)
                                .color(ink)
                                .size(88, 38)
                                .fit(),
                            E::new(Seek(i, k))
                                .id(7601)
                                .size(-1, 44)
                                .flex()
                                .color(primary),
                            label(format!("{k}٪"), 14, true)
                                .id(7602)
                                .color(ink)
                                .mid()
                                .size(41, 38),
                        ])
                        .gap(2),
                    );
                    let mut ops = vec![
                        flat("sliders_horizontal", "ضبط محسّن 4", primary, "strength").size(132, 42),
                        flat("check", "حفظ كافتراضي", primary, "default_look").size(134, 42),
                        flat("eye_off", "حجب بيانات", primary, "mask").size(110, 42),
                        flat(
                            "clipboard_check",
                            "فحص",
                            primary,
                            &format!("quality:{}", d.id),
                        )
                        .size(76, 42),
                        flat("images", "حفظ في الاستوديو", primary, "jpeg").size(144, 42),
                        pill(
                            "brush",
                            if p.tidy_edges {
                                "إلغاء التنظيف"
                            } else {
                                "تنظيف الحواف"
                            },
                            if p.tidy_edges { WHITE } else { primary },
                            if p.tidy_edges { primary } else { soft },
                            "edges",
                            40,
                        )
                        .size(132, 40),
                        undo(),
                        redo(),
                        ib("rotate_cw", "rotate", "تدوير"),
                    ];
                    if d.pages.len() > 1 {
                        ops.push(
                            pill(
                                "check_check",
                                "تطبيق التحسين على الكل",
                                primary,
                                soft,
                                "applyall",
                                40,
                            )
                            .size(197, 40),
                        );
                    }
                    body.push(E::new(Rail).add(vec![row(ops)]).size(-1, 52));
                }
                bottom.push(
                    pill(
                        "check",
                        if a.review.is_empty() {
                            "حفظ التعديلات"
                        } else {
                            "حفظ والتالي"
                        },
                        WHITE,
                        accent,
                        "apply",
                        50,
                    )
                    .flex(),
                );
                bottom.push(
                    pill("crop", "ضبط الحواف", ink, fill, "crop", 50)
                        .border(line_color)
                        .size(134, 50),
                );
            } else if screen == Crop {
                body.push(
                    row(vec![
                        hint("اسحب نقطة لإظهار العدسة").id(7704).mid().fit().flex(),
                        pill("scan", "Rust", primary, soft, "rustcrop", 40).size(76, 40),
                        pill("layers_2", "الإصدار 4", primary, soft, "v4crop", 40).size(102, 40),
                    ])
                    .size(-1, 44)
                    .gap(4),
                );
                body.push(row(vec![
                    tile("scan", "تحديد ذكي", "detect", false),
                    tile("crop", "تحديد منطقة", "regionmode", false).id(7705),
                    tile("focus", "محاذاة", "align", false),
                    tile("eye", "معاينة القص", "proof", false).id(7706),
                ]));
                let minor = |name: &str, op: &str| {
                    label(name, 13, true)
                        .mid()
                        .fit()
                        .color(primary)
                        .act(op)
                        .size(-1, 40)
                        .fill(soft, 12, 4)
                        .gap(2)
                        .flex()
                };
                body.push(
                    row(vec![
                        minor("البدائل", "gallery_crop"),
                        minor("صورة كاملة", "full"),
                        minor("أوسع", "widen"),
                        minor("أضيق", "narrow"),
                        ib("rotate_cw", "rotate", "تدوير"),
                    ])
                    .size(-1, 44),
                );
                body.push(
                    row(vec![
                        btn(GRIPS[a.corner], "nextcorner").id(7700).flex().fit(),
                        ib("arrow_right", "nudge:0", "يمين"),
                        ib("arrow_up", "nudge:1", "أعلى"),
                        ib("arrow_down", "nudge:2", "أسفل"),
                        ib("arrow_left", "nudge:3", "يسار"),
                    ])
                    .size(-1, 56),
                );
                bottom.push(pill("check", "قص ومعالجة", WHITE, accent, "acceptcrop", 50).flex());
                bottom.push(pill("x", "إلغاء", primary, soft, "back", 50).size(105, 50));
            } else {
                body.push(hint("اسحب مستطيلاً فوق المعلومات. يُحجب الجزء المحدد عند التصدير وتبقى الصورة الأصلية في النسخة الاحتياطية.").gap(9));
                bottom.push(pill("check", "تم", WHITE, accent, "back", 50).flex());
                bottom.push(pill("eraser", "إزالة آخر حجب", primary, soft, "unmask", 50).flex());
            }
            body.push(space(7));
            body.push(row(bottom).fill(bg, 0, 5));
            return Ok(col(body).fill(bg, 0, 8));
        }
        Preview => {
            let sheets = pdf::plan(l, a.one)?;
            let count = sheets.len();
            let has_cards = sheets[a.sheet].iter().any(|s| s.card);
            let mut body = vec![row(vec![
                ib("arrow_right", "back", "رجوع"),
                col(vec![
                    title(heading).fit(),
                    hint(&format!("{}  ·  {} صفحة", PAPERS[l.paper].0, count)).fit(),
                ])
                .flex(),
                ib("lock_keyhole", "private_pdf", "حماية PDF وعلامة مائية"),
                ib("share_2", "share", "مشاركة PDF"),
                ib(
                    "sliders_horizontal",
                    "paper_options",
                    "إعداد الورق ومعايرة الطابعة",
                ),
            ])
            .size(-1, 60)
            .fill(bg, 0, 6)];
            if has_cards {
                body.push(
                    row(vec![
                        pill("layers_2", "ترتيب تلقائي", ink, fill, "layout_reset", 47)
                            .border(line_color)
                            .flex(),
                        pill(
                            if l.marks { "circle_check" } else { "crop" },
                            "علامات القص",
                            if l.marks { primary } else { ink },
                            if l.marks { soft } else { fill },
                            "marks",
                            47,
                        )
                        .desc(if l.marks {
                            "إخفاء علامات القص"
                        } else {
                            "إظهار علامات القص"
                        })
                        .border(if l.marks { primary } else { line_color })
                        .flex(),
                        ib(
                            "zoom_in",
                            "paper_zoom",
                            "تكبير الورقة أو إعادتها لحجم العرض",
                        )
                        .id(7803),
                        ib("eye", "view", "فتح ملف PDF"),
                    ])
                    .gap(5),
                );
            }
            let im = if has_cards {
                let (w, h) = pdf::dimensions(l.paper, &sheets[a.sheet][0], 0, 0);
                let mut data = vec![
                    w,
                    h,
                    l.radius as f32 / 10.,
                    l.inset(),
                    pdf::GUIDE_START,
                    if l.marks { pdf::GUIDE_END } else { 0. },
                    l.spacing(),
                ];
                let items = &sheets[a.sheet];
                for (idx, item) in items.iter().enumerate() {
                    let first = items[..idx]
                        .iter()
                        .position(|m| m.page.id == item.page.id)
                        .unwrap_or(idx);
                    data.extend(item.rect);
                    data.push(first as f32);
                    data.extend(item.slot);
                }
                E::new(Board(data, a.sheet))
                    .size(-1, -1)
                    .id(7800)
                    .desc("اسحب البطاقة لنقلها على الورقة")
            } else {
                photo("paper.jpg", -1).id(7803).desc("معاينة الورقة")
            };
            let mut nav = vec![];
            if count > 1 {
                nav.push(ib("layers_2", "overview", "تمرير كل الأوراق"));
            }
            if a.sheet > 0 {
                nav.push(
                    flat(
                        "chevron_right",
                        "السابق",
                        primary,
                        &format!("sheet:{}", a.sheet - 1),
                    )
                    .flex(),
                );
            }
            nav.push(
                label(format!("{} / {count}", a.sheet + 1), 14, false)
                    .mid()
                    .color(sub)
                    .flex(),
            );
            if a.sheet + 1 < count {
                nav.push(
                    flat(
                        "chevron_left",
                        "التالي",
                        primary,
                        &format!("sheet:{}", a.sheet + 1),
                    )
                    .flex(),
                );
            }
            body.push(
                col(vec![
                    im.flex(),
                    row(nav).size(-1, if count > 1 { 49 } else { 31 }),
                ])
                .fill(if dark { bg } else { 0xe5ebf1 }, 0, 14)
                .flex(),
            );
            if !a.warn.is_empty() {
                body.push(
                    label(&a.warn, 12, false)
                        .fit()
                        .color(danger)
                        .mid()
                        .size(-1, 24),
                );
            }
            if has_cards {
                body.push(
                    hint("اسحب أي بطاقة مباشرة، وقرّب بإصبعين.")
                        .fit()
                        .mid()
                        .size(-1, 25),
                );
                let range = |id, k, name: &str, value: String| {
                    col(vec![
                        row(vec![
                            label(name, 14, true).color(ink).mid().flex(),
                            label(value, 13, true)
                                .color(primary)
                                .id(7801 + id as i32 - 6),
                        ]),
                        E::new(Seek(id, k)).color(primary).size(-1, 44),
                    ])
                    .flex()
                    .gap(6)
                };
                body.push(
                    row(vec![
                        range(
                            6,
                            ((l.gap_steps() as u32 * 100 + 15) / 30) as u8,
                            "المسافة",
                            format!("{} مم", l.spacing()),
                        ),
                        range(
                            7,
                            l.radius,
                            "الزوايا",
                            format!("{:.1} مم", l.radius as f32 / 10.),
                        ),
                    ])
                    .gap(3),
                );
            } else if let Some(item) = sheets[a.sheet].first().filter(|s| s.document) {
                let keep = item.page.keep_ratio;
                let option = |label: &str, tag: &str, active: bool| {
                    pill(
                        if active { "check" } else { "crop" },
                        label,
                        if active { WHITE } else { ink },
                        if active { accent } else { fill },
                        tag,
                        46,
                    )
                    .flex()
                };
                body.push(
                    row(vec![
                        option("ملء الورقة", "pagefit:0", !keep),
                        option("حفظ النسب", "pagefit:1", keep),
                        ib("zoom_in", "view", "فتح ملف PDF بالحجم الكامل"),
                    ])
                    .gap(5),
                );
            } else {
                body.push(flat(
                    "zoom_in",
                    "فتح ملف PDF بالحجم الكامل",
                    primary,
                    "view",
                ));
            }
            body.push(
                row(vec![
                    pill(
                        "printer",
                        "طباعة",
                        if dark { bg } else { WHITE },
                        if dark { primary } else { accent },
                        "print",
                        50,
                    )
                    .flex(),
                    pill("download", "حفظ PDF", ink, fill, "save", 50)
                        .border(line_color)
                        .flex(),
                    ib("house", "backhome", "الرئيسية"),
                ])
                .fill(bg, 0, 9),
            );
            return Ok(col(body).fill(bg, 0, 0));
        }
        Settings => {
            let option = |id, text: &str, act: &str| {
                row(vec![
                    icon(id, 37, 37, primary).fill(soft, 12, 9),
                    xspace(12),
                    label(text, 15, true).color(ink).fit().flex(),
                    ib("chevron_left", act, text).color(sub),
                ])
                .size(-1, 56)
                .act(act)
            };
            v.push(card(vec![
                option(
                    if dark { "sun" } else { "moon" },
                    if dark {
                        "العودة للوضع الفاتح"
                    } else {
                        "الوضع الليلي · AMOLED"
                    },
                    "night",
                ),
                option(
                    "shield_check",
                    if l.protect {
                        "السماح بلقطات الشاشة"
                    } else {
                        "منع تصوير الشاشة"
                    },
                    "protect",
                ),
                option(
                    "fingerprint",
                    if l.ask_unlock {
                        "إيقاف قفل الفتح"
                    } else {
                        "قفل الفتح ببصمة أو رمز الهاتف"
                    },
                    "lock",
                ),
                option(
                    "lock_keyhole",
                    if l.access.is_some() {
                        "إيقاف كلمة مرور الأرشيف"
                    } else {
                        "تفعيل كلمة مرور الأرشيف"
                    },
                    "archive_lock",
                ),
            ]));
            v.push(space(5));
            v.push(card(vec![
                title("لون الواجهة والخط").gap(4),
                row(colors
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        layer(vec![if i == tone {
                            icon("check", 20, 20, WHITE)
                        } else {
                            space(1)
                        }])
                        .fill(*c, 22, 2)
                        .act(format!("accent:{i}"))
                        .desc(
                            [
                                "أزرق",
                                "بنفسجي",
                                "أخضر",
                                "أحمر",
                                "ذهبي",
                                "وردي",
                                "سماوي",
                                "رمادي",
                            ][i],
                        )
                        .gap(3)
                        .flex()
                        .size(-1, 35)
                    })
                    .collect()),
                space(7),
                row(["بليكس", "المراعي", "تجوال", "أميري"]
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let tag = format!("font:{i}");
                        if l.font as usize == i {
                            main(s, &tag)
                        } else {
                            btn(s, &tag)
                        }
                        .size(-1, 46)
                        .flex()
                        .fit()
                    })
                    .collect()),
                option("sliders_horizontal", "خيارات المسح والتحسين", "prefs"),
                option("palette", "العربية  /  English", "language"),
                option("swatch_book", "تصميم الواجهة", "studio"),
                option("ruler", "الورق ومعايرة الطابعة", "paper_options"),
            ]));
            v.push(space(5));
            v.push(card(vec![
                title("ملفاتي").gap(4),
                option("folder_open", "مكتبة المستمسكات", "organizer"),
                option("archive", "أرشيف PDF", "archive"),
                option("lock_keyhole", "تصدير نسخة احتياطية مشفّرة", "backup"),
                option("folder_open", "استعادة نسخة Rust أو الإصدار 4", "open"),
                option("trash_2", "سلة المحذوفات", "bin"),
                option("info", "عن مستمسكاتي ومحرك المسح", "about"),
            ]));
        }
        Archive => {
            if a.archive.is_empty() {
                v.push(card(vec![
                    title("الأرشيف فارغ"),
                    hint("تظهر ملفات PDF هنا بعد إنشائها."),
                ]))
            }
            if !a.archive.is_empty() {
                v.push(card(vec![
                    hint("بحث بعنوان الملف أو المجلد أو التاريخ"),
                    row(vec![
                        E::new(Input(a.query.clone(), false))
                            .color(ink)
                            .fill(fill, 12, 9)
                            .flex()
                            .size(-1, 49),
                        xspace(6),
                        ib("search", "search", "بحث")
                            .fill(soft, 13, 10)
                            .color(primary),
                    ]),
                ]));
            }
            let needle = a.query.to_lowercase();
            let mut found = false;
            for (i, file) in a.archive.iter().enumerate() {
                let data = crate::archive::info(l, file);
                let date = crate::archive::date(data.created);
                if !format!("{} {} {date} {file}", data.title, data.folder)
                    .to_lowercase()
                    .contains(&needle)
                {
                    continue;
                }
                found = true;
                let mut items = vec![
                    title(&data.title),
                    hint(&format!(
                        "{date}  {}  {}",
                        data.folder,
                        if data.locked {
                            "· محمي بكلمة مرور"
                        } else {
                            ""
                        }
                    )),
                    row(vec![
                        btn("تسمية", &format!("rename_pdf:{i}")).flex(),
                        alert("حذف من الأرشيف", &format!("deletepdf:{i}")).flex(),
                    ]),
                ];
                let mut actions = vec![];
                for (caption, tag) in [
                    ("فتح", "view"),
                    ("حفظ", "save"),
                    ("مشاركة", "share"),
                    ("طباعة", "print"),
                ] {
                    if tag != "print" || !data.locked {
                        actions.push(btn(caption, &format!("{tag}:{i}")).flex());
                    }
                }
                items.push(row(actions));
                if data.locked {
                    items.push(hint("افتح الملف بقارئ PDF وأدخل كلمة المرور للطباعة."));
                }
                v.push(card(items));
            }
            if !found && !a.archive.is_empty() {
                v.push(hint("لا توجد نتائج مطابقة"));
            }
        }
        Trash => {
            for d in l.docs.iter().filter(|d| d.trash) {
                v.push(card(vec![
                    title(&d.name),
                    row(vec![
                        btn("استعادة", &format!("recover:{}", d.id)).flex(),
                        alert("حذف نهائي", &format!("discard:{}", d.id)).flex(),
                    ]),
                ]))
            }
            if v.is_empty() {
                v.push(hint("السلة فارغة").mid().gap(30));
            }
        }
        DeletePdf => v.push(card(vec![
            title("حذف ملف PDF من الأرشيف؟"),
            hint("تبقى الصور والملفات المحفوظة خارج التطبيق."),
            alert("حذف نهائي", "removepdf"),
            btn("إلغاء", "back"),
        ])),
        Delete | Discard => {
            let page = a.screen == Delete;
            v.push(card(vec![
                title(if page {
                    "حذف هذه الصفحة؟"
                } else {
                    "حذف المستند نهائيًا؟"
                }),
                hint("لا يمكن التراجع. لن تتغيّر ملفات PDF التي أنشأتها سابقًا."),
                alert("حذف نهائي", if page { "remove" } else { "destroy" }),
                btn("إلغاء", "back"),
            ]));
        }
        Backup | Restore | Rename => {
            let (msg,init,action)=match a.screen{
       Rename=>("الاسم",a.current()?.name.clone(),"named"),
       Backup=>("اختر كلمة مرور من 8 أحرف أو أكثر واحفظها. تشمل النسخة الأصول قبل الحجب، والتعديلات، والمجلدات، والسلة، وأرشيف PDF. أفرغ السلة أولًا لاستبعادها.",String::new(),"export"),
       _=>("أدخل كلمة مرور النسخة. يستورد الإصدار الرابع الصور المحفوظة بحجبها وملفات PDF دون استبدال الموجود.",String::new(),"restore")
    };
            v.push(card(vec![
                hint(msg),
                E::new(Input(init, a.screen != Rename))
                    .color(ink)
                    .fill(soft, 12, 10)
                    .gap(6),
                main("متابعة", action),
            ]));
        }
        UnlockArchive | PasswordSetup => {
            let (msg, action, caption) = if screen == UnlockArchive {
                (
                    "أدخل كلمة مرور الأرشيف لفتح مستمسكاتي.",
                    "pass_open",
                    "فتح مستمسكاتي",
                )
            } else if l.access.is_some() {
                (
                    "أدخل كلمة مرور الأرشيف الحالية لإيقاف القفل.",
                    "pass_set",
                    "إيقاف القفل",
                )
            } else if a.pending_password.is_some() {
                ("أعد كتابة كلمة المرور لتأكيدها.", "pass_set", "تفعيل القفل")
            } else {
                ("اختر كلمة مرور من ٨ أحرف أو أكثر. تُطلب عند فتح التطبيق. لا توجد خدمة لاستعادتها. هذا القفل لا يشفّر ملفاتك.","pass_set","متابعة")
            };
            v.push(card(vec![
                hint(msg),
                E::new(Input(String::new(), true))
                    .color(ink)
                    .fill(soft, 12, 10)
                    .gap(6),
                main(caption, action),
            ]));
        }
        Locked => v.push(main("فتح مستمسكاتي", "auth")),
    }
    if sheet {
        let sheet_head = col(vec![
            row(vec![col(vec![]).size(44, 4).fill(line_color, 5, 0)])
                .mid()
                .size(-1, 20),
            row(vec![
                title(heading).flex(),
                ib("x", "back", "إغلاق").fill(fill, 26, 12),
            ])
            .gap(4),
            space(7),
        ]);
        v.insert(0, sheet_head);
        v.push(space(16));
        let panel = E::new(Scroll)
            .add(vec![col(v).fill(surface, 0, 14)])
            .at(81)
            .fill(surface, 26, 0);
        let under = scene(a, Home)?.size(-1, -1).blur();
        return Ok(layer(vec![
            under,
            col(vec![])
                .size(-1, -1)
                .fill(0x142442, 0, 0)
                .opacity(113)
                .act("back"),
            panel,
        ])
        .size(-1, -1)
        .fill(bg, 0, 0));
    }
    v.push(space(16));
    let content = col(v).fill(bg, 0, if screen == Home { 13 } else { 10 });
    let mut root = vec![head];

    root.push(E::new(Scroll).add(vec![content]).flex());
    if !foot.is_empty() {
        root.push(row(foot).fill(surface, 0, 9).border(line_color));
    }
    Ok(col(root).fill(bg, 0, 0))
}

// Camera controls use the same native view renderer as the desk and editor.
// Only the camera surface and its drawing callbacks are supplied by Android.
pub fn scanner(title: &str, continuous: bool) -> Element {
    let black = 0xff000000;
    let slate = 0x181b22;
    let blue = 0x9dc6ff;
    let mut lens = layer(vec![]).fill(black, 0, 0).flex();
    lens.native_id = 7401;
    let mut status = label("ضع المستمسك داخل الإطار", 14, true)
        .mid()
        .fit()
        .color(WHITE)
        .fill(slate, 17, 7)
        .size(-1, 40)
        .gap(8);
    status.native_id = 7402;
    let mut count = label(
        if continuous {
            "الصفحة ١"
        } else {
            "لقطة واحدة"
        },
        14,
        true,
    )
    .mid()
    .color(blue)
    .size(107, 40)
    .fill(slate, 21, 3);
    count.native_id = 7403;
    let cmd = |id, tag: &str, desc: &str| {
        icon(id, 47, 47, WHITE)
            .fill(slate, 24, 12)
            .act(tag)
            .desc(desc)
    };
    let mut take = layer(vec![col(vec![]).size(64, 64).fill(WHITE, 36, 0)])
        .size(78, 78)
        .fill(black, 40, 0)
        .border(WHITE)
        .act("shutter")
        .desc("التقاط الصفحة");
    take.native_id = 7404;
    let mut last = if continuous {
        cmd("undo_2", "drop", "حذف آخر لقطة")
    } else {
        cmd("focus", "focus", "إعادة التركيز")
    };
    last.native_id = 7405;
    let mut done = if continuous {
        pill("check", "تم", black, blue, "finish", 47).size(84, 47)
    } else {
        pill("camera", "النظام", WHITE, slate, "external", 47).size(89, 47)
    };
    done.native_id = 7406;
    col(vec![
        row(vec![
            cmd("x", "close", "إغلاق الكاميرا"),
            xspace(10),
            label(title, 18, true).fit().color(WHITE).flex(),
            cmd("zap", "flash", "المصباح"),
        ])
        .size(-1, 64),
        row(vec![
            count,
            xspace(10),
            label(
                if continuous {
                    "صوّر الصفحات تباعًا ثم اضغط تم"
                } else {
                    "أظهر حواف المستمسك الأربع"
                },
                13,
                false,
            )
            .color(0xd2d9e8)
            .fit()
            .flex(),
        ])
        .gap(6),
        lens,
        row(vec![
            label("التقاط عند الثبات", 13, true)
                .mid()
                .color(0xdce8ff)
                .fill(slate, 20, 4)
                .act("steady")
                .size(-1, 41)
                .fit()
                .gap(4)
                .flex(),
            label("الأوضح من ثلاث", 13, true)
                .mid()
                .color(0xdce8ff)
                .fill(slate, 20, 4)
                .act("best")
                .size(-1, 41)
                .fit()
                .gap(4)
                .flex(),
        ]),
        status,
        row(vec![
            col(vec![done]).mid().flex(),
            take,
            col(vec![last]).mid().flex(),
        ])
        .mid()
        .size(-1, 105),
        label("المس المعاينة للتركيز", 12, false)
            .mid()
            .color(0xbac2d0)
            .size(-1, 30),
    ])
    .fill(black, 0, 12)
}
