part of 'main.dart';

Future<void> beginScan(String source) async {
  final category = await sheet<String>(
    () => tr('نوع المستمسك', 'Document type'),
    (ctx) => LayoutBuilder(
      builder: (c, box) {
        final cols = box.maxWidth < 305 || app.scale > 115 ? 2 : 3;
        return GridView.count(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          crossAxisCount: cols,
          crossAxisSpacing: 9,
          mainAxisSpacing: 9,
          childAspectRatio: cols == 2 ? 1.24 : .93,
          children: [
            for (int i = 0; i < types.length; i++)
              Material(
                color: app.bg,
                borderRadius: BorderRadius.circular(17),
                clipBehavior: Clip.antiAlias,
                child: InkWell(
                  onTap: () => Navigator.pop(ctx, types[i]),
                  child: Padding(
                    padding: const EdgeInsets.all(6),
                    child: FittedBox(
                      fit: BoxFit.scaleDown,
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(
                            typeIcons[i],
                            color: Color(
                              (app.dark ? darkColors : lightColors)[i % 8],
                            ),
                            size: 34,
                          ),
                          gap(10),
                          SizedBox(
                            width: 105,
                            child: Text(
                              localTitle(types[i]),
                              textAlign: TextAlign.center,
                              style: const TextStyle(
                                fontSize: 14,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
          ],
        );
      },
    ),
  );
  if (category == null) return;
  bool pair = false;
  if (source == 'multi' && isCard(category)) {
    final grouping = await sheet<bool>(
      () => tr('ترتيب صور المعرض', 'Gallery order'),
      (c) => Column(
        children: [
          tile(
            Icons.photo_library_outlined,
            tr('كل صورة بطاقة مستقلة', 'Separate cards'),
            () => Navigator.pop(c, false),
          ),
          tile(
            Icons.flip_to_back,
            tr('أمامي ثم خلفي لكل بطاقة', 'Front then back for each card'),
            () => Navigator.pop(c, true),
          ),
        ],
      ),
    );
    if (grouping == null) return;
    pair = grouping;
  }
  await acquire(category, source, pair: pair);
}

Future<void> addFace(Doc d, {int index = -1}) =>
    acquire(d.category, 'choose', existing: d, index: index);
Future<void> editDoc(Doc d, int index) async {
  await editImage(d.category, d, index, null, false);
}

Future<void> acquire(
  String category,
  String source, {
  Doc? existing,
  int index = -1,
  bool pair = false,
}) async {
  final card = isCard(category), multi = source == 'multi';
  final pos = index < 0 ? existing?.pages.length ?? 0 : index;
  final face = card && pos < 2
      ? (pos == 0 ? tr('الوجه الأمامي', 'Front') : tr('الوجه الخلفي', 'Back'))
      : tr('صفحة ${pos + 1}', 'Page ${pos + 1}');
  final title = '${localTitle(category)} · $face';
  if (source == 'choose') {
    final selected = await sheet<String>(
      () => title,
      (ctx) => Row(
        children: [
          Expanded(
            child: action(
              Icons.photo_camera_outlined,
              tr('الكاميرا', 'Camera'),
              () => Navigator.pop(ctx, 'camera'),
              main: true,
            ),
          ),
          gap(),
          Expanded(
            child: action(
              Icons.photo_library_outlined,
              tr('المعرض', 'Gallery'),
              () => Navigator.pop(ctx, 'gallery'),
            ),
          ),
        ],
      ),
    );
    if (selected == null) return;
    source = selected;
  }
  final files = await work(
    () async => await invoke(source == 'camera' ? 'camera' : 'gallery', {
      'card': card,
      'accent': app.color.toARGB32(),
      'title': title,
      'multi': multi,
    }),
    error: tr(
      'تعذّر فتح الصورة. تحقق من إذن الكاميرا أو الاستوديو.',
      'Could not acquire an image. Check camera and gallery access.',
    ),
  );
  if (files == null) return;
  Doc? target = existing;
  try {
    for (int i = 0; i < files.length; i++) {
      final doc = await editImage(
        category,
        target,
        index,
        files[i],
        source == 'camera',
        step: files.length > 1 ? '${i + 1}/${files.length}' : '',
      );
      if (doc == null) break;
      target = multi && (!card || pair && i.isEven) ? doc : null;
    }
  } finally {
    for (final path in files) {
      await invoke('discard', {'path': path});
    }
  }
}

Future<Data?> analyzeImage(Data args) async {
  try {
    return asMap(await invoke('analyze', args));
  } on PlatformException catch (failure) {
    // Native errors carry only the exception type. Never display paths or document data.
    notify(switch (failure.message) {
      'FileNotFoundException' => tr(
        'لم يعد ملف الصورة متاحًا. أعد اختياره أو التقاطه.',
        'The photo is no longer available. Select or capture it again.',
      ),
      'OutOfMemoryError' => tr(
        'الذاكرة غير كافية. أغلق التطبيقات الأخرى وأعد المحاولة.',
        'Not enough memory. Close other apps and try again.',
      ),
      'DecodeException' || 'IllegalArgumentException' => tr(
        'تعذّر فتح هذه الصورة. جرّب نسخة بصيغة JPG أو PNG.',
        'Could not decode the photo. Try a JPG or PNG copy.',
      ),
      _ => tr(
        'تعذّر تجهيز معاينة الصورة. أعد المحاولة.',
        'Could not prepare a preview. Please try again.',
      ),
    });
    return null;
  }
}

Future<Doc?> editImage(
  String category,
  Doc? d,
  int index,
  String? path,
  bool camera, {
  String step = '',
}) async {
  final args = {
    'id': d?.id,
    'category': category,
    'title': d?.title ?? category,
    'index': index,
    'source': path,
    'camera': camera,
    'card': isCard(category),
  };
  final data = await work(() => analyzeImage(args));
  if (data == null) return null;
  final saved = await page<Doc>(Editor({...args, ...data}, step));
  if (saved != null) {
    app.selected.add(saved.id);
    await app.load();
  }
  return saved;
}

const fullQuad = [Offset.zero, Offset(1, 0), Offset(1, 1), Offset(0, 1)];
List<Offset> decodeQuad(List a) => [
  for (int i = 0; i < 8; i += 2) Offset(a[i].toDouble(), a[i + 1].toDouble()),
];
List<Offset> rotateQuad(List<Offset> p) => [
  for (int i in [3, 0, 1, 2]) Offset(1 - p[i].dy, p[i].dx),
];
Offset handle(List<Offset> p, int i) =>
    i < 4 ? p[i] : (p[i - 4] + p[(i - 3) % 4]) / 2;
bool valid(List<Offset> p) {
  double area = 0;
  for (int i = 0; i < 4; i++) {
    final a = p[i], b = p[(i + 1) % 4], c = p[(i + 2) % 4];
    final x = b - a, y = c - b;
    if (x.dx * y.dy - x.dy * y.dx < .00051) return false;
    area += a.dx * b.dy - a.dy * b.dx;
  }
  return area >= .0301;
}

List<Offset> moved(List<Offset> p, int n, Offset delta) {
  final indices = n < 4 ? [n] : [n - 4, (n - 3) % 4];
  double dx = delta.dx, dy = delta.dy;
  for (final i in indices) {
    dx = dx.clamp(-p[i].dx, 1 - p[i].dx);
    dy = dy.clamp(-p[i].dy, 1 - p[i].dy);
  }
  final out = [...p];
  for (final i in indices) {
    out[i] += Offset(dx, dy);
  }
  return valid(out) ? out : p;
}

class Editor extends StatefulWidget {
  final Data item;
  final String step;
  const Editor(this.item, this.step, {super.key});
  @override
  State<Editor> createState() => _EditorState();
}

class _EditorState extends State<Editor> {
  Data get data => widget.item;
  late int turns = data['turns'] ?? 0;
  late List<Offset> corners = data['quad'] != null
      ? decodeQuad(data['quad'])
      : app.options['detect'] == false
      ? fullQuad
      : decodeQuad(data['auto']);
  final history = <(int, List<Offset>)>[];
  int active = 0;
  bool dragging = false;
  int pointer = -1;
  Offset last = Offset.zero;
  void record() {
    history.add((turns, corners));
    if (history.length > 50) history.removeAt(0);
  }

  void undo() {
    if (history.isNotEmpty)
      setState(() {
        final last = history.removeLast();
        turns = last.$1;
        corners = last.$2;
      });
  }

  List<Offset> adjusted(String kind) {
    var q = decodeQuad(data[kind]);
    for (int i = 0; i < turns; i++) {
      q = rotateQuad(q);
    }
    return q;
  }

  void change(List<Offset> q) {
    setState(() {
      record();
      corners = q;
    });
  }

  Future<void> process() async {
    final result = await page<Doc>(
      Enhance({
        ...data,
        'turns': turns,
        'quad': [
          for (final p in corners) ...[p.dx, p.dy],
        ],
      }),
    );
    if (mounted && result != null) Navigator.pop(context, result);
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          heading(tr('ضبط الحواف', 'Crop edges')),
          hint('${localTitle(data['category'])} ${widget.step}'),
        ],
      ),
      actions: [
        IconButton(
          onPressed: history.isNotEmpty ? undo : null,
          tooltip: tr('تراجع', 'Undo'),
          icon: const Icon(Icons.undo_rounded),
        ),
      ],
    ),
    body: Padding(
      padding: const EdgeInsets.fromLTRB(14, 8, 14, 10),
      child: Column(
        children: [
          Expanded(
            child: LayoutBuilder(
              builder: (c, box) {
                final aspect = turns.isEven
                    ? data['width'] / data['height']
                    : data['height'] / data['width'];
                final w = math
                    .min(box.maxWidth - 42, (box.maxHeight - 42) * aspect)
                    .toDouble()
                    .clamp(1.0, box.maxWidth);
                final rect = Rect.fromCenter(
                  center: Offset(box.maxWidth / 2, box.maxHeight / 2),
                  width: w,
                  height: w / aspect,
                );
                Offset screen(Offset p) =>
                    rect.topLeft + Offset(p.dx * w, p.dy * rect.height);
                final focus = screen(handle(corners, active));
                Widget image() => RotatedBox(
                  quarterTurns: turns,
                  child: Image.memory(
                    data['image'],
                    fit: BoxFit.fill,
                    gaplessPlayback: true,
                  ),
                );
                final lens = math.min(
                  116.0,
                  math.min(box.maxWidth, box.maxHeight) * .39,
                );
                return Listener(
                  behavior: HitTestBehavior.opaque,
                  onPointerDown: (e) {
                    if (pointer != -1) return;
                    int which = 0;
                    double dist = 38;
                    for (int i = 0; i < 8; i++) {
                      final d = (e.localPosition - screen(handle(corners, i)))
                          .distance;
                      if (d < dist) {
                        dist = d;
                        which = i;
                      }
                    }
                    if (dist >= 38) return;
                    pointer = e.pointer;
                    last = e.localPosition;
                    setState(() {
                      record();
                      active = which;
                      dragging = true;
                    });
                  },
                  onPointerMove: (e) {
                    if (e.pointer != pointer) return;
                    final delta = e.localPosition - last;
                    last = e.localPosition;
                    setState(
                      () => corners = moved(
                        corners,
                        active,
                        Offset(delta.dx / w, delta.dy / rect.height),
                      ),
                    );
                  },
                  onPointerUp: (e) {
                    if (e.pointer == pointer)
                      setState(() {
                        dragging = false;
                        pointer = -1;
                      });
                  },
                  onPointerCancel: (e) {
                    if (e.pointer == pointer)
                      setState(() {
                        dragging = false;
                        pointer = -1;
                      });
                  },
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(20),
                    child: ColoredBox(
                      color: const Color(0xff0e1013),
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          const CustomPaint(painter: DotGrid()),
                          Positioned.fromRect(rect: rect, child: image()),
                          CustomPaint(
                            painter: CropLines(
                              [for (final p in corners) screen(p)],
                              active,
                              app.color,
                              rect,
                            ),
                          ),
                          if (dragging)
                            Positioned(
                              left: focus.dx < box.maxWidth / 2
                                  ? box.maxWidth - lens - 5
                                  : 5,
                              top: 5,
                              width: lens,
                              height: lens,
                              child: ClipOval(
                                child: ColoredBox(
                                  color: Colors.black,
                                  child: Stack(
                                    children: [
                                      Positioned(
                                        width: w * 2.7,
                                        height: rect.height * 2.7,
                                        left:
                                            lens / 2 -
                                            (focus.dx - rect.left) * 2.7,
                                        top:
                                            lens / 2 -
                                            (focus.dy - rect.top) * 2.7,
                                        child: image(),
                                      ),
                                      Positioned.fill(
                                        child: DecoratedBox(
                                          decoration: BoxDecoration(
                                            shape: BoxShape.circle,
                                            border: Border.all(
                                              color: app.color,
                                              width: 3,
                                            ),
                                          ),
                                        ),
                                      ),
                                      const Center(
                                        child: Icon(
                                          Icons.add,
                                          size: 25,
                                          color: Colors.white,
                                          shadows: [Shadow(blurRadius: 3)],
                                        ),
                                      ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
          gap(10),
          hint(
            data['uncertain'] == true
                ? tr(
                    'راجع الحدود، بعض الحواف غير واضحة.',
                    'Check the edges. Some borders are uncertain.',
                  )
                : tr(
                    'اسحب الزوايا أو منتصف الضلع، أو استخدم الأسهم.',
                    'Drag a corner or edge handle, or use the arrows.',
                  ),
          ),
          gap(10),
          Row(
            children: [
              for (final (icon, label, fn)
                  in <(IconData, String, VoidCallback)>[
                    (
                      Icons.crop_free_rounded,
                      tr('تلقائي', 'Auto'),
                      () => change(adjusted('auto')),
                    ),
                    (
                      Icons.layers_outlined,
                      tr('بديل', 'Alt'),
                      () => change(adjusted('alternate')),
                    ),
                    (
                      Icons.fit_screen_outlined,
                      tr('كاملة', 'Full'),
                      () => change(fullQuad),
                    ),
                    (
                      Icons.rotate_right,
                      tr('تدوير', 'Rotate'),
                      () => setState(() {
                        record();
                        turns = (turns + 1) % 4;
                        corners = rotateQuad(corners);
                      }),
                    ),
                  ])
                Expanded(
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 3),
                    child: Material(
                      color: app.fill,
                      borderRadius: BorderRadius.circular(14),
                      child: InkWell(
                        onTap: fn,
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 9),
                          child: Column(
                            children: [
                              Icon(icon, size: 23),
                              gap(3),
                              hint(label),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
          gap(6),
          Directionality(
            textDirection: TextDirection.ltr,
            child: Row(
              children: [
                for (final (icon, delta) in [
                  (Icons.arrow_left_rounded, const Offset(-1, 0)),
                  (Icons.arrow_downward_rounded, const Offset(0, 1)),
                  (Icons.arrow_upward_rounded, const Offset(0, -1)),
                  (Icons.arrow_right_rounded, const Offset(1, 0)),
                ])
                  IconButton(
                    onPressed: () =>
                        change(moved(corners, active, delta * .002)),
                    icon: Icon(icon),
                  ),
                const Spacer(),
                hint(
                  active < 4
                      ? tr('زاوية ${active + 1}', 'Corner ${active + 1}')
                      : tr('ضلع ${active - 3}', 'Side ${active - 3}'),
                ),
              ],
            ),
          ),
        ],
      ),
    ),
    bottomNavigationBar: bar([
      Expanded(
        child: action(
          Icons.auto_fix_high_outlined,
          tr('قص ومعالجة', 'Crop and enhance'),
          process,
          main: true,
        ),
      ),
    ]),
  );
}

class DotGrid extends CustomPainter {
  const DotGrid();
  @override
  void paint(Canvas c, Size size) {
    final p = Paint()..color = Colors.white12;
    for (double x = 10; x < size.width; x += 15) {
      for (double y = 10; y < size.height; y += 15) {
        c.drawCircle(Offset(x, y), .9, p);
      }
    }
  }

  @override
  bool shouldRepaint(DotGrid old) => false;
}

class CropLines extends CustomPainter {
  final List<Offset> points;
  final int active;
  final Color color;
  final Rect rect;
  CropLines(this.points, this.active, this.color, this.rect);
  @override
  void paint(Canvas c, Size size) {
    final shape = Path()..addPolygon(points, true);
    c.drawPath(
      Path.combine(PathOperation.difference, Path()..addRect(rect), shape),
      Paint()..color = Colors.black54,
    );
    c.drawPath(
      shape,
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2,
    );
    final border = Paint()
      ..color = Colors.black87
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2;
    for (int i = 0; i < 8; i++) {
      final h = handle(points, i);
      final fill = Paint()..color = i == active ? Colors.white : color;
      if (i < 4) {
        c.drawCircle(h, 10, fill);
        c.drawCircle(h, 10, border);
      } else {
        c.save();
        c.translate(h.dx, h.dy);
        c.rotate((points[(i - 3) % 4] - points[i - 4]).direction);
        final r = RRect.fromRectAndRadius(
          const Rect.fromLTWH(-14, -6, 28, 12),
          const Radius.circular(6),
        );
        c.drawRRect(r, fill);
        c.drawRRect(r, border);
        c.restore();
      }
    }
  }

  @override
  bool shouldRepaint(CropLines old) => true;
}

class Enhance extends StatefulWidget {
  final Data item;
  const Enhance(this.item, {super.key});
  @override
  State<Enhance> createState() => _EnhanceState();
}

class _EnhanceState extends State<Enhance> {
  late int mode =
      widget.item['mode'] ??
      (app.options['enhance'] != false && widget.item['blue'] == true ? 3 : 0);
  late List<int> strength = List<int>.from(
    widget.item['strength'] ??
        (app.options['enhance'] == false ? [0, 0, 0, 0] : app.strength),
  );
  bool compare = false, processing = true, error = false;
  Uint8List? before, after;
  Timer? timer;
  int ticket = 0;
  Data args() => {
    for (final key in [
      'id',
      'category',
      'title',
      'index',
      'source',
      'quad',
      'turns',
    ])
      key: widget.item[key],
    'mode': mode,
    'strength': [...strength],
  };
  @override
  void initState() {
    super.initState();
    preview();
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  void preview() {
    timer?.cancel();
    final generation = ++ticket;
    processing = true;
    timer = Timer(const Duration(milliseconds: 135), () async {
      try {
        final result = await invoke('process', args());
        if (mounted && generation == ticket)
          setState(() {
            before = result['before'];
            after = result['after'];
            processing = false;
            error = false;
          });
      } catch (e) {
        if (mounted && generation == ticket)
          setState(() {
            processing = false;
            error = true;
          });
      }
    });
  }

  void update(VoidCallback fn) {
    setState(() {
      fn();
      preview();
    });
  }

  Future<void> save() async {
    final doc = await work(
      () async => Doc(asMap(await invoke('save', args()))),
    );
    if (mounted && doc != null) Navigator.pop(context, doc);
  }

  @override
  Widget build(BuildContext context) {
    final image = compare ? before : after;
    return PopScope(
      canPop: !app.busy,
      child: Scaffold(
        appBar: AppBar(
          title: heading(tr('تحسين الصورة', 'Enhance scan')),
          actions: [
            TextButton(
              onPressed: () => update(() {
                mode = 0;
                strength = [0, 0, 0, 0];
              }),
              child: Text(tr('الأصل', 'Original')),
            ),
          ],
        ),
        body: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            GestureDetector(
              onTapDown: (_) => setState(() => compare = true),
              onTapUp: (_) => setState(() => compare = false),
              onTapCancel: () => setState(() => compare = false),
              child: Container(
                decoration: BoxDecoration(
                  color: app.surface,
                  borderRadius: BorderRadius.circular(18),
                ),
                height: MediaQuery.sizeOf(context).height * .32,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    if (image != null)
                      ClipRRect(
                        borderRadius: BorderRadius.circular(17),
                        child: Image.memory(
                          image,
                          fit: BoxFit.contain,
                          gaplessPlayback: true,
                        ),
                      ),
                    if (processing)
                      const Center(child: CircularProgressIndicator()),
                    if (error)
                      Center(
                        child: action(
                          Icons.refresh,
                          tr('إعادة المحاولة', 'Retry'),
                          () => update(() {}),
                        ),
                      ),
                    if (compare)
                      Align(
                        alignment: Alignment.topCenter,
                        child: Chip(label: Text(tr('قبل المعالجة', 'Before'))),
                      ),
                  ],
                ),
              ),
            ),
            gap(8),
            Center(
              child: hint(
                tr(
                  'اضغط مطوّلًا على الصورة لمقارنتها بالأصل',
                  'Press and hold to compare with original',
                ),
              ),
            ),
            if (widget.item['soft'] == true)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text(
                  tr(
                    'قد تكون التفاصيل ضبابية. تأكّد من وضوح الأرقام قبل الحفظ.',
                    'Details may be blurry. Check readability before saving.',
                  ),
                  style: TextStyle(color: app.color),
                ),
              ),
            gap(),
            Wrap(
              spacing: 7,
              runSpacing: 5,
              children: [
                for (final (i, label) in [
                  tr('طبيعي', 'Natural'),
                  tr('محسّن', 'Vivid'),
                  tr('رمادي', 'Grey'),
                  tr('توازن اللون', 'Balance'),
                ].indexed)
                  ChoiceChip(
                    label: Text(label),
                    selected: mode == i,
                    onSelected: (_) => update(() => mode = i),
                  ),
              ],
            ),
            gap(),
            panel(
              Column(
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: heading(tr('المعالجة', 'Processing'), size: 16),
                      ),
                      TextButton(
                        onPressed: () => update(() {
                          strength = app.strength;
                          mode = widget.item['blue'] == true ? 3 : 0;
                        }),
                        child: Text(tr('تلقائي', 'Auto')),
                      ),
                    ],
                  ),
                  sliders(strength, (i, v) => update(() => strength[i] = v)),
                ],
              ),
            ),
          ],
        ),
        bottomNavigationBar: bar([
          Expanded(
            child: action(
              Icons.crop,
              tr('الحدود', 'Crop'),
              () => Navigator.pop(context),
            ),
          ),
          gap(9),
          Expanded(
            flex: 2,
            child: action(
              Icons.check,
              tr('حفظ الصورة', 'Save scan'),
              error || processing ? null : save,
              main: true,
            ),
          ),
        ]),
      ),
    );
  }
}
