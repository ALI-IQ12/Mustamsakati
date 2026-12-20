part of 'main.dart';

Future<void> beginScan(String source) async {
  final category = await sheet<String>(
    () => source == 'camera'
        ? tr('تصوير مستمسك', 'Scan document')
        : source == 'gallery'
        ? tr('اختيار من المعرض', 'From gallery')
        : tr('نوع المستمسك', 'Document type'),
    (ctx) {
      const icons = [
        'id-card',
        'house',
        'book-open',
        'grid-2x2',
        'contact',
        'credit-card',
        'car',
        'scan-face',
        'file-text',
      ];
      final colors = [
        app.color,
        app.dark ? const Color(0xffffbf79) : const Color(0xff934906),
        app.dark ? const Color(0xffc5caff) : const Color(0xff9da7f7),
      ];
      Widget pick(String key, String text, String icon, bool main) =>
          FilledButton(
            style: FilledButton.styleFrom(
              minimumSize: const Size(0, 52),
              backgroundColor: main ? app.tint : app.fill,
              side: main ? null : BorderSide(color: app.line),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(14),
              ),
            ),
            onPressed: () => Navigator.pop(ctx, key),
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                children: [
                  glyph(icon, size: 21, color: main ? app.color : app.ink),
                  gap(8),
                  fitLabel(text, size: 15, color: main ? app.color : app.ink),
                ],
              ),
            ),
          );
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (source != 'multi') ...[
            gap(12),
            pick(
              'auto',
              tr('اقتراح النوع تلقائيًا', 'Suggest type'),
              'sparkles',
              true,
            ),
            gap(14),
            Text(
              tr('أو حدّد نوع المستمسك', 'Or select document type'),
              style: TextStyle(color: app.sub, fontSize: 14),
            ),
            gap(13),
          ],
          GridView.count(
            shrinkWrap: true,
            padding: EdgeInsets.zero,
            physics: const NeverScrollableScrollPhysics(),
            crossAxisCount: 3,
            crossAxisSpacing: 9,
            mainAxisSpacing: 9,
            children: [
              for (int i = 0; i < 9; i++)
                Material(
                  color: app.fill,
                  shape: RoundedRectangleBorder(
                    side: BorderSide(color: app.line),
                    borderRadius: BorderRadius.circular(14),
                  ),
                  clipBehavior: Clip.antiAlias,
                  child: InkWell(
                    onTap: () => Navigator.pop(ctx, types[i]),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 4,
                        vertical: 6,
                      ),
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          glyph(icons[i], color: colors[i % 3], size: 25),
                          gap(9),
                          Flexible(
                            child: fitLabel(
                              i == 8
                                  ? tr('مستند رسمي', 'Official document')
                                  : localTitle(types[i]),
                              size: 13,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
            ],
          ),
          if (source != 'multi') ...[
            gap(10),
            pick(
              'split',
              tr('استخراج عدة بطاقات من صورة', 'Extract multiple cards'),
              'layers',
              false,
            ),
          ],
        ],
      );
    },
  );
  if (category == null) return;
  if (category == 'split') {
    await acquire(types.first, source, split: true);
    return;
  }
  if (category == 'auto') {
    await acquire(types.first, source, guess: true);
    return;
  }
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
  bool split = false,
  bool guess = false,
}) async {
  final card = isCard(category), multi = source == 'multi';
  final pos = index < 0 ? existing?.pages.length ?? 0 : index;
  final face = card && pos < 2
      ? (pos == 0 ? tr('الوجه الأمامي', 'Front') : tr('الوجه الخلفي', 'Back'))
      : tr('صفحة ${pos + 1}', 'Page ${pos + 1}');
  final title = split
      ? tr('عدة بطاقات', 'Multiple cards')
      : guess
      ? tr('اقتراح النوع', 'Suggest type')
      : '${localTitle(category)} · $face';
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
      for (final k in ['steady', 'burst', 'buzz']) k: app.options[k] == true,
    }),
    error: tr(
      'تعذّر فتح الصورة. تحقق من إذن الكاميرا أو الاستوديو.',
      'Could not acquire an image. Check camera and gallery access.',
    ),
  );
  if (files == null) return;
  Doc? target = existing;
  Doc? ask;
  try {
    for (int i = 0; i < files.length; i++) {
      if (split) {
        await extractCards(files[i], source == 'camera');
        break;
      }
      final doc = await editImage(
        category,
        target,
        index,
        files[i],
        source == 'camera',
        guess: guess,
        checkSimilar: !multi,
        step: files.length > 1 ? '${i + 1}/${files.length}' : '',
      );
      if (doc == null) break;
      if (existing == null && !multi && doc.card && doc.pages.length == 1)
        ask = doc;
      target = multi && (!card || pair && i.isEven) ? doc : null;
    }
  } finally {
    for (final path in files) {
      await invoke('discard', {'path': path});
    }
  }
  if (ask != null) await offerBack(ask);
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
  bool guess = false,
  bool checkSimilar = true,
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
  final state = <String, dynamic>{...args, ...data, 'existing': path == null};
  if (d == null &&
      (guess ||
          checkSimilar &&
              (isDuplicate(data) ||
                  data['reverse'] == true &&
                      missingBack(category).isNotEmpty))) {
    if (!await reviewType(state, guess)) return null;
  }
  if (app.options['draft'] != null) {
    if (!await confirm(
      tr('استبدال المسودة؟', 'Replace draft?'),
      tr(
        'لديك مسودة سابقة. استأنفها من الرئيسية أو استبدلها.',
        'An unfinished edit is available on Home.',
      ),
      tr('استبدال', 'Replace'),
    ))
      return null;
    await clearDraft();
  }
  await stash(state);
  if (path != null &&
      app.quick &&
      app.options['detect'] != false &&
      step.isEmpty &&
      data['uncertain'] == false &&
      data['soft'] != true &&
      data['glare'] != true &&
      await quickReview(state))
    return null;
  final saved = await page<Doc>(Editor(state, step));
  if (app.options['draft'] != null) await clearDraft();
  if (saved != null) {
    app.selected.add(saved.id);
    await app.load();
    await app.persist();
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
  final future = <(int, List<Offset>)>[];
  final view = TransformationController();
  bool snap = true;
  int active = 0;
  Timer? _timer;
  void snapshot() {
    _timer?.cancel();
    _timer = Timer(const Duration(milliseconds: 400), () {
      if (mounted)
        updateDraft({
          'quad': flatten(corners),
          'turns': turns,
          'resumeEnhance': false,
          if ((data['masks'] as List? ?? []).isNotEmpty) 'redraw': true,
        });
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    view.dispose();
    super.dispose();
  }

  bool dragging = false;
  int pointer = -1;
  Offset last = Offset.zero;
  @override
  void initState() {
    super.initState();
    if (data['existing'] == true || data['resumeEnhance'] == true)
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) process();
      });
  }

  void record() {
    future.clear();
    snapshot();
    history.add((turns, corners));
    if (history.length > 50) history.removeAt(0);
  }

  void undo() {
    if (history.isNotEmpty)
      setState(() {
        future.add((turns, corners));
        snapshot();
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

  Future<void> chooseOne(List<Offset> next) async {
    if (!valid(next)) return;
    if (areaOf(next) < .62 * areaOf(corners) &&
        !await confirm(
          tr('التحديد أصغر بكثير', 'Smaller crop'),
          tr(
            'قد يختفي جزء من المستمسك. هل تريد اعتماد الحدود الجديدة؟',
            'Parts may be lost. Use these edges?',
          ),
          tr('اعتماد', 'Use'),
        ))
      return;
    if (mounted) change(next);
  }

  Future<void> chooseBounds() async {
    final options = <List<Offset>>[];
    void add(List<Offset> q) {
      if (!valid(q) || options.any((v) => sameBounds(v, q, .012))) return;
      options.add(q);
    }

    add(adjusted('auto'));
    for (final a in data['proposals'] ?? []) {
      var q = decodeQuad(a);
      for (int i = 0; i < turns; i++) {
        q = rotateQuad(q);
      }
      if (areaOf(q) >= .55 * areaOf(adjusted('auto'))) add(q);
      if (options.length >= 4) break;
    }
    final best = adjusted('auto');
    add([for (int i = 0; i < 4; i++) Offset.lerp(best[i], fullQuad[i], .16)!]);
    if (options.length < 2) {
      // Borderless photos may have no external contour. Keep a manual inset as a visible choice.
      add([
        for (final p in fullQuad) Offset.lerp(p, const Offset(.5, .5), .07)!,
      ]);
    }
    add(adjusted('alternate'));
    add(fullQuad);
    final pick = await selectRegions(data, options, turns, false);
    if (mounted && pick != null && pick.isNotEmpty)
      await chooseOne(options[pick.keys.first]);
  }

  Future<void> process() async {
    if (app.busy) return;
    final changed =
        data['quad'] != null &&
        (turns != (data['turns'] ?? 0) ||
            !sameBounds(corners, decodeQuad(data['quad']), .00001));
    if (changed && (data['masks'] as List? ?? []).isNotEmpty) {
      if (!await confirm(
        tr('راجع مناطق الحجب', 'Review masks'),
        tr(
          'تغيّرت الحدود. أعد رسم الحجب على الصورة الجديدة قبل حفظها.',
          'Crop changed. Redraw redactions before saving.',
        ),
        tr('إعادة الرسم', 'Redraw'),
      ))
        return;
      data['masks'] = [];
      data['redraw'] = true;
    }
    data['dirty'] = changed || data['dirty'] == true || history.isNotEmpty;
    data['turns'] = turns;
    data['quad'] = flatten(corners);
    _timer?.cancel();
    updateDraft(data);
    final result = await page<Object>(Enhance(data));
    if (!mounted) return;
    if (result is Doc) {
      Navigator.pop(context, result);
    } else if (result == 'exit') {
      Navigator.pop(context);
    } else if (result == 'replace') {
      await replacePhoto(data);
      if (mounted) Navigator.pop(context);
    } else {
      setState(() {});
    }
  }

  @override
  Widget build(BuildContext context) => PopScope<Doc>(
    canPop: !app.busy && history.isEmpty && data['dirty'] != true,
    onPopInvokedWithResult: (popped, result) async {
      if (!popped && !app.busy && await abandon() && context.mounted)
        Navigator.pop(context);
    },
    child: Scaffold(
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            heading(tr('ضبط الحواف', 'Crop edges')),
            FittedBox(
              fit: BoxFit.scaleDown,
              child: hint('${sideLabel(data)} ${widget.step}'),
            ),
          ],
        ),
        actions: [
          IconButton(
            tooltip: tr('التقاط الحافة', 'Snap edges'),
            onPressed: () => setState(() => snap = !snap),
            icon: Icon(Icons.adjust, color: snap ? app.color : app.sub),
          ),
          IconButton(
            tooltip: tr('إعادة', 'Redo'),
            onPressed: future.isEmpty
                ? null
                : () => setState(() {
                    history.add((turns, corners));
                    final last = future.removeLast();
                    turns = last.$1;
                    corners = last.$2;
                    snapshot();
                  }),
            icon: const Icon(Icons.redo),
          ),

          IconButton(
            icon: const Icon(Icons.health_and_safety_outlined),
            tooltip: tr('فحص الصورة', 'Quality'),
            onPressed: () async {
              if (await quality(data) && mounted) {
                await replacePhoto(data);
                if (mounted) Navigator.pop(context);
              }
            },
          ),
          IconButton(
            onPressed: history.isEmpty
                ? null
                : () => setState(() {
                    turns = history.first.$1;
                    corners = history.first.$2;
                    history.clear();
                    future.clear();
                    snapshot();
                  }),
            tooltip: tr('استعادة الحدود', 'Reset edges'),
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
                  return InteractiveViewer(
                    transformationController: view,
                    maxScale: 4,
                    panEnabled: !dragging,
                    scaleEnabled: !dragging,
                    child: Listener(
                      behavior: HitTestBehavior.opaque,
                      onPointerDown: (e) {
                        if (pointer != -1) return;
                        int which = 0;
                        double dist = 38;
                        for (int i = 0; i < 8; i++) {
                          final d =
                              (e.localPosition - screen(handle(corners, i)))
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
                        if (e.pointer == pointer) {
                          if (snap) {
                            final diff =
                                handle(adjusted('auto'), active) -
                                handle(corners, active);
                            if (diff.distance < .016) {
                              corners = moved(corners, active, diff);
                              tapFeedback();
                            }
                          }
                          snapshot();
                        }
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
                          color: app.dark
                              ? const Color(0xff0e1013)
                              : const Color(0xffe7edf3),
                          child: Stack(
                            fit: StackFit.expand,
                            children: [
                              const CustomPaint(painter: DotGrid()),
                              Positioned.fromRect(rect: rect, child: image()),
                              CustomPaint(
                                painter: CropLines(
                                  [for (final p in corners) screen(p)],
                                  active,
                                  Color(darkColors[app.accent]),
                                  rect,
                                  (data['weakEdge'] ?? -1) < 0
                                      ? -1
                                      : ((data['weakEdge'] as int) + turns) % 4,
                                ),
                              ),
                              if (!dragging)
                                Positioned(
                                  left: 8,
                                  bottom: 8,
                                  child: IconButton.filled(
                                    tooltip: tr('تكبير', 'Zoom'),
                                    style: IconButton.styleFrom(
                                      backgroundColor: Colors.black54,
                                      foregroundColor: Colors.white,
                                    ),
                                    icon: const Icon(Icons.zoom_in),
                                    onPressed: () {
                                      view.value = view.value.isIdentity()
                                          ? (Matrix4.identity()
                                              ..translateByDouble(
                                                -box.maxWidth / 2,
                                                -box.maxHeight / 2,
                                                0,
                                                1,
                                              )
                                              ..scaleByDouble(2, 2, 1, 1))
                                          : Matrix4.identity();
                                    },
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
                        tr('تحديد ذكي', 'Auto'),
                        () => chooseOne(adjusted('auto')),
                      ),
                      (Icons.layers_outlined, tr('بديل', 'Alt'), chooseBounds),
                      (
                        Icons.fit_screen_outlined,
                        tr('صورة كاملة', 'Full'),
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
                    (Icons.arrow_back_rounded, const Offset(-1, 0)),
                    (Icons.arrow_downward_rounded, const Offset(0, 1)),
                    (Icons.arrow_upward_rounded, const Offset(0, -1)),
                    (Icons.arrow_forward_rounded, const Offset(1, 0)),
                  ])
                    IconButton(
                      style: IconButton.styleFrom(
                        backgroundColor: app.surface,
                        side: BorderSide(color: app.line),
                      ),
                      onPressed: () =>
                          change(moved(corners, active, delta * .002)),
                      icon: Icon(icon),
                    ),
                  const Spacer(),
                  Flexible(
                    child: hint(
                      active < 4
                          ? tr(
                              [
                                'أعلى اليسار',
                                'أعلى اليمين',
                                'أسفل اليمين',
                                'أسفل اليسار',
                              ][active],
                              'Corner ${active + 1}',
                            )
                          : tr('ضلع ${active - 3}', 'Side ${active - 3}'),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
      bottomNavigationBar: bar([
        Expanded(
          flex: 2,
          child: action(
            Icons.auto_fix_high_outlined,
            tr('قص ومعالجة', 'Crop and enhance'),
            process,
            main: true,
          ),
        ),
        gap(8),
        Expanded(
          child: action(
            Icons.undo,
            tr('تراجع', 'Undo'),
            history.isEmpty ? null : undo,
          ),
        ),
      ]),
    ),
  );
}

class DotGrid extends CustomPainter {
  const DotGrid();
  @override
  void paint(Canvas c, Size size) {
    final p = Paint()..color = app.dark ? Colors.white12 : Colors.black12;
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
  final int weak;
  CropLines(this.points, this.active, this.color, this.rect, [this.weak = -1]);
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
    if (weak >= 0)
      c.drawLine(
        points[weak],
        points[(weak + 1) % 4],
        Paint()
          ..color = Colors.orange
          ..strokeWidth = 3,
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
