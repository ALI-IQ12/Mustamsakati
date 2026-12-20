part of 'main.dart';

final _positions = <String, List<double>>{};
String _layoutId = '';
Data layoutRequest() {
  final ids = [
    for (final d in app.queue)
      for (int copy = 0; copy < copies(d); copy++) d.id,
  ];
  final opt = printOptions;
  final key = jsonEncode([
    ids,
    for (final d in app.queue) [d.pages, d.width, d.height, d.category],
    opt['gap'],
    opt['format'],
    opt['layout'],
    opt['compact'],
    app.options['calibration'],
  ]);
  if (key != _layoutId) {
    _layoutId = key;
    _positions.clear();
  }
  return {
    'ids': ids,
    ...opt,
    'positions': _positions,
    'calibration': app.options['calibration'] ?? 1.0,
  };
}

Future<List<Data>> sheets() async {
  final result = asMap(await invoke('plan', layoutRequest()));
  return (result['sheets'] as List)
      .map(
        (s) => {...asMap(s), 'boxes': (s['boxes'] as List).map(asMap).toList()},
      )
      .toList();
}

Rect bounds(Data b) => Rect.fromLTWH(b['x'], b['y'], b['w'], b['h']);
String? collision(Data sheet, Data b) {
  if (!b['card']) return null;
  final r = bounds(b);
  for (final Data other in sheet['boxes']) {
    if (other['key'] != b['key'] && r.deflate(.001).overlaps(bounds(other)))
      return tr('بطاقتان متداخلتان', 'Overlapping cards');
  }
  if (r.left < 3 ||
      r.top < 3 ||
      r.right > sheet['width'] - 3 ||
      r.bottom > sheet['height'] - 3)
    return tr('اقتربت البطاقة من حافة الورقة', 'Close to paper edge');
  return null;
}

Future<bool> preflight(bool save) async {
  final plan = await work(
    sheets,
    error: tr('تأكد أن القياس مناسب للورق', 'Check the card fits this sheet'),
  );
  if (plan == null) return false;
  final errors = <String>{};
  final seen = <int>{};
  for (final s in plan) {
    for (final Data b in s['boxes']) {
      final issue = collision(s, b);
      if (issue != null) errors.add(issue);
    }
  }
  for (final d in app.queue) {
    if (d.card && d.pages.length == 1)
      errors.add('${d.name} · ${tr("الوجه الخلفي غير مضاف", "Missing back")}');
    for (final face in await inspectDoc(d)) {
      if (face['score'] < 60 || face['glare'] == true)
        errors.add(
          '${d.name} · ${tr("راجع جودة الصورة", "Review image quality")}',
        );
      if (!seen.add(face['fingerprint']))
        errors.add(
          '${d.name} · ${tr("صورة متشابهة أو مكررة", "Potential duplicate")}',
        );
    }
  }
  final ok = await sheet<bool>(
    () => tr('فحص قبل الطباعة', 'Print check'),
    (c) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        panel(
          Row(
            children: [
              Icon(
                errors.isEmpty ? Icons.check_circle : Icons.info_outline,
                color: app.color,
              ),
              gap(),
              Expanded(
                child: Text(
                  '${printOptions['format']} · ${plan.length} ${tr('صفحة', 'pages')} · ${app.queue.length} ${tr('مستمسك', 'documents')}',
                ),
              ),
            ],
          ),
          color: app.tint,
        ),
        gap(),
        for (final e in errors)
          Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Row(
              children: [
                const Icon(Icons.warning_amber, color: Colors.orange),
                gap(),
                Expanded(child: Text(e)),
              ],
            ),
          ),
        hint(
          tr(
            'للمقاس الطبيعي اختر الحجم الفعلي 100٪ في إعدادات الطابعة.',
            'Use 100% size for accurate scale.',
          ),
        ),
        gap(),
        action(
          save ? Icons.file_download_outlined : Icons.print_outlined,
          save ? tr('متابعة الحفظ', 'Continue saving') : tr('طباعة', 'Print'),
          () => Navigator.pop(c, true),
          main: true,
        ),
        TextButton(
          onPressed: () => Navigator.pop(c, false),
          child: Text(tr('رجوع للمراجعة', 'Review')),
        ),
      ],
    ),
  );
  return ok == true;
}

Future<void> calibrate() async {
  double measured = 100 / (app.options['calibration'] ?? 1.0);
  await sheet(
    () => tr('معايرة الطابعة', 'Calibrate printer'),
    (c) => StatefulBuilder(
      builder: (c, set) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          hint(
            tr(
              'اطبع خط 100 مم بالحجم الفعلي دون تصغير. قِس الخط بالمسطرة وأدخل طوله. يُطبّق التصحيح على البطاقات فقط.',
              'Print at actual size. Measure the 100 mm line. Only cards are corrected.',
            ),
          ),
          gap(),
          action(
            Icons.straighten,
            tr('طباعة مسطرة 100 مم', 'Print 100 mm ruler'),
            () async {
              final pdf = await work(() => invoke('calibration').then(asMap));
              if (pdf != null) await printNow(pdf);
            },
          ),
          gap(),
          Center(
            child: heading(
              '${measured.toStringAsFixed(1)} mm · ${(10000 / measured).toStringAsFixed(1)}%',
            ),
          ),
          Slider(
            value: measured.clamp(94.0, 106.0),
            min: 94,
            max: 106,
            divisions: 120,
            onChanged: (v) => set(() => measured = v),
          ),
          action(Icons.check, tr('اعتماد المعايرة', 'Apply calibration'), () {
            app.set('calibration', 100 / measured);
            Navigator.pop(c);
          }, main: true),
          TextButton(
            onPressed: () => set(() => measured = 100),
            child: Text(tr('استعادة 100٪', 'Reset')),
          ),
        ],
      ),
    ),
  );
}

class Desk extends StatefulWidget {
  const Desk({super.key});
  @override
  State<Desk> createState() => _DeskState();
}

class _DeskState extends State<Desk> {
  List<Data> plans = [];
  int seq = 0;
  bool zoom = false, failed = false, drag = false, loading = true;
  Timer? pending;
  @override
  void initState() {
    super.initState();
    reload();
  }

  @override
  void dispose() {
    pending?.cancel();
    super.dispose();
  }

  void reload({bool delay = false}) {
    final n = ++seq;
    pending?.cancel();
    setState(() => loading = true);
    pending = Timer(Duration(milliseconds: delay ? 90 : 0), () async {
      try {
        final result = await sheets();
        if (mounted && seq == n)
          setState(() {
            plans = result;
            failed = false;
            loading = false;
          });
      } catch (_) {
        if (mounted && seq == n)
          setState(() {
            failed = true;
            loading = false;
          });
      }
    });
  }

  Widget slider(String k, String name, double max, int steps) {
    final v = (printOptions[k] as num).toDouble();
    return Expanded(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(child: fitLabel(name, size: 13)),
              fitLabel(
                '${v.toStringAsFixed(1)} ${tr('مم', 'mm')}',
                size: 12,
                color: app.color,
              ),
            ],
          ),
          Slider(
            value: v,
            max: max,
            divisions: steps,
            padding: const EdgeInsets.symmetric(vertical: 16, horizontal: 8),
            onChanged: (x) {
              app.options[k] = x;
              reload(delay: true);
            },
            onChangeEnd: (_) => app.persist(),
          ),
        ],
      ),
    );
  }

  Widget paper(Data s) {
    final double w = s['width'], h = s['height'];
    return AspectRatio(
      aspectRatio: w / h,
      child: Container(
        decoration: const BoxDecoration(
          color: Colors.white,
          boxShadow: [BoxShadow(color: Colors.black12, blurRadius: 9)],
        ),
        child: LayoutBuilder(
          builder: (c, size) {
            final scale = size.maxWidth / w;
            Widget box(Data b) {
              final rect = bounds(b), warn = collision(s, b);
              return Positioned(
                left: rect.left * scale,
                top: rect.top * scale,
                width: rect.width * scale,
                height: rect.height * scale,
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onPanStart: !b['card'] || zoom
                      ? null
                      : (_) => setState(() => drag = true),
                  onPanEnd: (_) => setState(() => drag = false),
                  onPanCancel: () => setState(() => drag = false),
                  onPanUpdate: !b['card'] || zoom
                      ? null
                      : (e) => setState(() {
                          b['x'] = ((b['x'] as double) + e.delta.dx / scale)
                              .clamp(0.0, w - rect.width);
                          b['y'] = ((b['y'] as double) + e.delta.dy / scale)
                              .clamp(0.0, h - rect.height);
                          _positions[b['key']] = [b['x'], b['y']];
                        }),
                  child: DecoratedBox(
                    position: DecorationPosition.foreground,
                    decoration: BoxDecoration(
                      border: warn != null
                          ? Border.all(color: Colors.deepOrange, width: 2)
                          : null,
                    ),
                    child: CustomPaint(
                      painter: printOptions['guides'] && b['card']
                          ? Marks()
                          : null,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(
                          b['radius'] * scale,
                        ),
                        child: Stack(
                          fit: StackFit.expand,
                          children: [
                            RotatedBox(
                              quarterTurns: b['turn'] ? 1 : 0,
                              child: Image.file(
                                File(b['path']),
                                fit: BoxFit.fill,
                                cacheWidth: zoom ? 1740 : 800,
                                errorBuilder: (_, _, _) =>
                                    const Icon(Icons.broken_image),
                              ),
                            ),
                            if (printOptions['water'] != '')
                              Center(
                                child: Transform.rotate(
                                  angle: -.42,
                                  child: FractionallySizedBox(
                                    widthFactor: .80,
                                    child: Center(
                                      child: fitLabel(
                                        printOptions['water'],
                                        size: rect.shortestSide * scale * .095,
                                        color: const Color(0x82691d2f),
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              );
            }

            return Stack(
              textDirection: TextDirection.ltr,
              children: [for (final Data b in s['boxes']) box(b)],
            );
          },
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext c) {
    final warnings = [
      for (final s in plans)
        for (final Data b in s['boxes']) collision(s, b),
    ].whereType<String>().toSet();
    final available = !failed && !loading && plans.isNotEmpty;
    final list = ListView.builder(
      physics: drag ? const NeverScrollableScrollPhysics() : null,
      padding: const EdgeInsets.all(16),
      itemCount: plans.length,
      itemBuilder: (c, i) => Column(
        children: [
          paper(plans[i]),
          gap(6),
          hint('${i + 1} / ${plans.length}'),
          gap(),
        ],
      ),
    );
    return Scaffold(
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            heading(tr('معاينة الطباعة', 'Print preview')),
            hint(
              '${printOptions['format']} · ${plans.length} ${tr('صفحة', 'pages')}',
            ),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.tune),
            onPressed: () async {
              await paperSettings(fromPreview: true);
              if (mounted) reload();
            },
          ),
        ],
      ),
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 4, 12, 9),
            child: Row(
              children: [
                Expanded(
                  flex: 5,
                  child: action(
                    Icons.layers_outlined,
                    tr('ترتيب تلقائي', 'Auto'),
                    () {
                      _positions.clear();
                      reload();
                    },
                  ),
                ),
                gap(7),
                Expanded(
                  flex: 4,
                  child: action(
                    Icons.straighten,
                    tr('معايرة', 'Scale'),
                    () async {
                      await calibrate();
                      if (mounted) reload();
                    },
                  ),
                ),
                gap(6),
                IconButton(
                  onPressed: () => setState(() => zoom = !zoom),
                  icon: Icon(zoom ? Icons.zoom_out : Icons.zoom_in),
                ),
              ],
            ),
          ),
          if (loading) const LinearProgressIndicator(minHeight: 2),
          Expanded(
            child: ColoredBox(
              color: app.dark
                  ? const Color(0xff17191c)
                  : const Color(0xffe7ecf2),
              child: failed
                  ? Center(
                      child: hint(
                        tr(
                          'تعذّر ترتيب البطاقات. غيّر المقاس أو الورق.',
                          'Choose a larger paper size.',
                        ),
                      ),
                    )
                  : zoom
                  ? InteractiveViewer(maxScale: 4, child: list)
                  : list,
            ),
          ),
          gap(5),
          if (warnings.isNotEmpty)
            Text(
              warnings.first,
              style: const TextStyle(color: Colors.deepOrange),
            )
          else
            hint(
              zoom
                  ? tr(
                      'قرّب بإصبعين، ثم ألغِ التكبير للتحريك',
                      'Pinch, then exit zoom to move cards',
                    )
                  : tr(
                      'اسحب أي وجه على الورقة لضبط موضعه بالمليمتر.',
                      'Drag a side to reposition it.',
                    ),
            ),
          gap(6),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 15),
            child: Row(
              children: [
                slider('gap', tr('المسافة', 'Gap'), 15, 30),
                gap(18),
                slider('radius', tr('الزوايا', 'Radius'), 9, 90),
              ],
            ),
          ),
        ],
      ),
      bottomNavigationBar: bar([
        Expanded(
          child: action(
            Icons.print_outlined,
            tr('طباعة', 'Print'),
            available ? () => output('print') : null,
            main: true,
          ),
        ),
        gap(7),
        Expanded(
          child: action(
            Icons.file_download_outlined,
            tr('حفظ PDF', 'Save PDF'),
            available ? () => output('save') : null,
          ),
        ),
        gap(6),
        IconButton(
          tooltip: tr('الرئيسية', 'Home'),
          onPressed: () => Navigator.pop(c),
          icon: const Icon(Icons.home_outlined),
        ),
      ]),
    );
  }
}

class Marks extends CustomPainter {
  @override
  void paint(Canvas c, Size s) {
    final p = Paint()
      ..color = Colors.black45
      ..strokeWidth = .7;
    for (final x in [0.0, s.width])
      for (final y in [0.0, s.height]) {
        final anchor = Offset(x, y);
        c.drawLine(anchor, anchor + Offset(x == 0 ? -4 : 4, 0), p);
        c.drawLine(anchor, anchor + Offset(0, y == 0 ? -4 : 4), p);
      }
  }

  @override
  bool shouldRepaint(Marks old) => false;
}

class MiniSheet extends StatefulWidget {
  final String revision;
  const MiniSheet(this.revision, {super.key});
  @override
  State<MiniSheet> createState() => _MiniSheetState();
}

class _MiniSheetState extends State<MiniSheet> {
  List<Data> plan = [];
  Timer? timer;
  void refresh() {
    timer?.cancel();
    final rev = widget.revision;
    timer = Timer(const Duration(milliseconds: 130), () async {
      try {
        final next = await sheets();
        if (mounted && widget.revision == rev) setState(() => plan = next);
      } catch (_) {
        if (mounted) setState(() => plan = []);
      }
    });
  }

  @override
  void initState() {
    super.initState();
    refresh();
  }

  @override
  void didUpdateWidget(MiniSheet old) {
    super.didUpdateWidget(old);
    if (old.revision != widget.revision) refresh();
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext c) {
    if (plan.isEmpty) return const SizedBox.shrink();
    final s = plan.first;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: panel(
        Row(
          children: [
            SizedBox(
              height: 110,
              child: AspectRatio(
                aspectRatio: s['width'] / s['height'],
                child: ColoredBox(
                  color: Colors.white,
                  child: LayoutBuilder(
                    builder: (c, b) {
                      final scale = b.maxWidth / s['width'];
                      return Stack(
                        textDirection: TextDirection.ltr,
                        children: [
                          for (final Data box in s['boxes'])
                            Positioned(
                              left: box['x'] * scale,
                              top: box['y'] * scale,
                              width: box['w'] * scale,
                              height: box['h'] * scale,
                              child: CustomPaint(
                                painter: printOptions['guides']
                                    ? Marks()
                                    : null,
                                child: ClipRRect(
                                  borderRadius: BorderRadius.circular(
                                    scale * box['radius'],
                                  ),
                                  child: Stack(
                                    fit: StackFit.expand,
                                    children: [
                                      if (app.private)
                                        ColoredBox(color: app.line)
                                      else
                                        RotatedBox(
                                          quarterTurns: box['turn'] ? 1 : 0,
                                          child: Image.file(
                                            File(box['path']),
                                            fit: BoxFit.fill,
                                            cacheWidth: 140,
                                            errorBuilder: (_, _, _) =>
                                                const SizedBox(),
                                          ),
                                        ),
                                      if (printOptions['water'] != '')
                                        Transform.rotate(
                                          angle: -.42,
                                          child: fitLabel(
                                            printOptions['water'],
                                            size: 7,
                                            color: Colors.black45,
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                        ],
                      );
                    },
                  ),
                ),
              ),
            ),
            gap(16),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  heading(tr('معاينة سريعة', 'Quick preview'), size: 15),
                  hint(
                    '${plan.length} ${tr('صفحة', 'pages')} · ${s['width']} × ${s['height']} mm',
                  ),
                ],
              ),
            ),
          ],
        ),
        color: app.fill,
      ),
    );
  }
}
