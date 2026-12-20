part of 'main.dart';

List<int> tuning(dynamic raw) {
  final values = List<int>.from(raw);
  return List<int>.generate(
    6,
    (i) => i < values.length ? values[i].clamp(0, 100) : 0,
  );
}

List<List<int>> profiles(bool blue) => [
  [0, 0, 0, 0, 0, 0, 0],
  [blue ? 3 : 0, ...app.strength],
  [0, 16, 18, 7, 8, 6, 10],
  [1, 68, 72, 30, 38, 8, 38],
  [1, 48, 44, 25, 16, 12, 72],
  [2, 18, 26, 10, 12, 0, 22],
  [4, 36, 72, 26, 24, 0, 42],
  [3, 18, 24, 8, 12, 5, 14],
  [1, 22, 32, 14, 18, 12, 20],
];
List<String> get presetTitles => [
  tr('الأصلية', 'Original'),
  tr('تلقائي', 'Auto'),
  tr('طبيعي', 'Natural'),
  tr('سكنر', 'Scan'),
  tr('وضوح عالٍ', 'Sharp'),
  tr('رمادي', 'Grey'),
  tr('أبيض وأسود', 'B&W'),
  tr('توازن اللون', 'Balance'),
  tr('محسّن', 'Vivid'),
];
List<Rect> unpackMasks(List values) => [
  for (final m in values) Rect.fromLTRB(m[0], m[1], m[2], m[3]),
];
List<List<double>> packMasks(List<Rect> masks) => [
  for (final m in masks) [m.left, m.top, m.right, m.bottom],
];

class Enhance extends StatefulWidget {
  final Data item;
  const Enhance(this.item, {super.key});
  @override
  State<Enhance> createState() => _EnhanceState();
}

class _EnhanceState extends State<Enhance> {
  Data get item => widget.item;
  late final presets = profiles(item['blue'] == true)
    ..[1] = autoProfile({...item, 'blue': item['blue'] == true});
  late int mode =
      item['mode'] ?? (app.options['enhance'] == false ? 0 : presets[1].first);
  late List<int> strength = tuning(
    item['strength'] ??
        (app.options['enhance'] == false
            ? List.filled(6, 0)
            : presets[1].skip(1).toList()),
  );
  late List<Rect> masks = unpackMasks(item['masks'] ?? []);
  late int preset = presets.indexWhere(
    (p) => p.first == mode && p.skip(1).join(',') == strength.join(','),
  );
  bool dirty = false,
      processing = true,
      error = false,
      compare = true,
      holding = false;
  Data? rendered;
  List<dynamic> samples = [];
  int tool = 0, seq = 0;
  double divider = .5;
  Timer? timer;
  Data args() => {
    for (final k in [
      'id',
      'category',
      'title',
      'index',
      'source',
      'quad',
      'turns',
    ])
      k: item[k],
    'mode': mode,
    'strength': strength,
    'masks': packMasks(masks),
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

  final past = <Data>[], future = <Data>[];
  Data capture() => {
    'mode': mode,
    'preset': preset,
    'strength': [...strength],
    'masks': [...masks],
  };
  void checkpoint() {
    future.clear();
    past.add(capture());
    if (past.length > 40) past.removeAt(0);
  }

  void restore(List<Data> from, List<Data> to) {
    if (from.isEmpty) return;
    to.add(capture());
    final state = from.removeLast();
    setState(() {
      mode = state['mode'];
      preset = state['preset'];
      strength = List<int>.from(state['strength']);
      masks = List<Rect>.from(state['masks']);
      dirty = true;
      preview();
    });
  }

  void preview() {
    timer?.cancel();
    final ticket = ++seq;
    processing = true;
    error = false;
    timer = Timer(const Duration(milliseconds: 120), () async {
      try {
        updateDraft({
          ...args(),
          'resumeEnhance': true,
          'redraw': item['redraw'] == true,
        });
        final result = asMap(
          await invoke('process', {
            ...args(),
            'samples': samples.isEmpty,
            'presets': presets,
          }),
        );
        if (!mounted || ticket != seq) return;
        setState(() {
          rendered = result;
          processing = false;
          samples = result['samples'] ?? samples;
        });
      } catch (_) {
        if (mounted && ticket == seq)
          setState(() {
            error = true;
            processing = false;
          });
      }
    });
  }

  void adjust(int index) {
    setState(() {
      dirty = true;
      checkpoint();
      preset = index;
      mode = presets[index].first;
      strength = presets[index].skip(1).toList();
      preview();
    });
  }

  bool get blocked => item['redraw'] == true && masks.isEmpty;
  Future<void> redact() async {
    if (rendered == null) return;
    final changed = await page<List<Rect>>(MaskEditor(rendered!, masks));
    if (changed != null && mounted)
      setState(() {
        checkpoint();
        masks = changed;
        updateDraft(args());
        dirty = true;
      });
  }

  Future<void> save() async {
    if (blocked) {
      await redact();
      return;
    }
    final doc = await work(
      () async => Doc(asMap(await invoke('save', args()))),
    );
    if (mounted && doc != null) Navigator.pop(context, doc);
  }

  Future<void> export() async {
    if (blocked) {
      await redact();
      return;
    }
    final water = await input(
      tr('تصدير JPG · علامة مائية اختيارية', 'Export JPG · optional watermark'),
      initial: printOptions['water'],
      optional: true,
    );
    if (water == null) return;
    await work(() async {
      final path = await invoke('exportJpeg', {...args(), 'water': water});
      try {
        final name = item['title'].toString().replaceAll(RegExp(r'[/\\]'), '_');
        if (await invoke('export', {'path': path, 'name': '$name.jpg'}) == true)
          notify(tr('تم تصدير الصورة', 'Image exported'));
      } finally {
        await invoke('discard', {'path': path});
      }
    });
  }

  Future<void> leave([String target = 'exit']) async {
    if (app.busy) return;
    if ((dirty || item['dirty'] == true || item['existing'] != true) &&
        !await abandon())
      return;
    if (mounted) Navigator.pop(context, target);
  }

  Widget photo({StateSetter? refresh, bool zoomed = false}) {
    void change(VoidCallback f) {
      setState(f);
      refresh?.call(() {});
    }

    final result = rendered;
    if (error)
      return Center(
        child: action(
          Icons.refresh,
          tr('إعادة المحاولة', 'Retry'),
          () => setState(preview),
        ),
      );
    if (result == null) return const Center(child: CircularProgressIndicator());
    return Stack(
      alignment: Alignment.center,
      children: [
        Center(
          child: AspectRatio(
            aspectRatio: result['ratio'],
            child: LayoutBuilder(
              builder: (c, box) {
                void move(double x) =>
                    change(() => divider = (x / box.maxWidth).clamp(0, 1));
                return GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onHorizontalDragStart: compare && !zoomed
                      ? (d) => move(d.localPosition.dx)
                      : null,
                  onHorizontalDragUpdate: compare && !zoomed
                      ? (d) => move(d.localPosition.dx)
                      : null,
                  onLongPressStart: (_) => change(() => holding = true),
                  onLongPressEnd: (_) => change(() => holding = false),
                  onLongPressCancel: () => change(() => holding = false),
                  child: Stack(
                    fit: StackFit.expand,
                    children: [
                      Image.memory(
                        result['after'],
                        fit: BoxFit.fill,
                        gaplessPlayback: true,
                      ),
                      if (compare || holding)
                        ClipRect(
                          clipper: Reveal(holding ? 1 : divider),
                          child: Image.memory(
                            result['before'],
                            fit: BoxFit.fill,
                            gaplessPlayback: true,
                          ),
                        ),
                      maskLayer(masks),
                      if (compare && !holding) ...[
                        Positioned(
                          left: box.maxWidth * divider - 1,
                          top: 0,
                          bottom: 0,
                          width: 2,
                          child: const ColoredBox(color: Colors.white),
                        ),
                        Positioned(
                          left: box.maxWidth * divider - 16,
                          top: box.maxHeight / 2 - 16,
                          child: const CircleAvatar(
                            radius: 16,
                            backgroundColor: Colors.white,
                            child: Icon(
                              Icons.swap_horiz,
                              size: 20,
                              color: Colors.black,
                            ),
                          ),
                        ),
                      ],
                    ],
                  ),
                );
              },
            ),
          ),
        ),
        if (compare)
          for (final before in [true, false])
            Positioned(
              top: 5,
              left: before ? 6 : null,
              right: before ? null : 6,
              child: IgnorePointer(
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 9,
                    vertical: 4,
                  ),
                  decoration: BoxDecoration(
                    color: Colors.black87,
                    borderRadius: BorderRadius.circular(12),
                  ),
                  child: Text(
                    before ? tr('قبل', 'Before') : tr('بعد', 'After'),
                    style: const TextStyle(color: Colors.white, fontSize: 12),
                  ),
                ),
              ),
            ),
        if (processing)
          const Positioned(
            bottom: 0,
            left: 0,
            right: 0,
            child: LinearProgressIndicator(),
          ),
      ],
    );
  }

  void zoom() async {
    final wasSplit = compare;
    compare = true;
    await page<void>(
      StatefulBuilder(
        builder: (c, refresh) => Scaffold(
          backgroundColor: Colors.black,
          appBar: AppBar(title: heading(tr('مقارنة', 'Compare'))),
          body: SafeArea(
            child: Column(
              children: [
                Expanded(
                  child: InteractiveViewer(
                    maxScale: 8,
                    child: photo(refresh: refresh, zoomed: true),
                  ),
                ),
                Directionality(
                  textDirection: TextDirection.ltr,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 16),
                    child: Row(
                      children: [
                        Text(
                          tr('قبل', 'Before'),
                          style: const TextStyle(color: Colors.white),
                        ),
                        Expanded(
                          child: Slider(
                            value: divider,
                            onChanged: (v) => refresh(() => divider = v),
                          ),
                        ),
                        Text(
                          tr('بعد', 'After'),
                          style: const TextStyle(color: Colors.white),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    if (mounted)
      setState(() {
        compare = wasSplit;
        holding = false;
      });
  }

  @override
  Widget build(BuildContext context) {
    final ready = !error && !processing && rendered != null;
    final tools = [
      Icons.document_scanner_outlined,
      Icons.tonality,
      Icons.deblur,
      Icons.cleaning_services_outlined,
      Icons.palette_outlined,
      Icons.center_focus_strong,
    ];
    return PopScope<Object>(
      canPop: false,
      onPopInvokedWithResult: (popped, result) {
        if (!popped) leave();
      },
      child: Scaffold(
        appBar: AppBar(
          title: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              heading(tr('تحسين الصورة', 'Enhance'), size: 18),
              FittedBox(fit: BoxFit.scaleDown, child: hint(sideLabel(item))),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => setState(() => compare = !compare),
              style: TextButton.styleFrom(
                backgroundColor: compare ? app.tint : null,
              ),
              child: Row(
                children: [
                  const Icon(Icons.compare, size: 17),
                  gap(5),
                  Text(tr('مقارنة', 'Compare')),
                ],
              ),
            ),
          ],
        ),
        body: ListView(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
          children: [
            Container(
              height: math.max(
                196.0,
                MediaQuery.sizeOf(context).height -
                    MediaQuery.paddingOf(context).vertical -
                    384,
              ),
              decoration: BoxDecoration(
                color: app.dark ? app.surface : const Color(0xffe7edf3),
                borderRadius: BorderRadius.circular(19),
              ),
              clipBehavior: Clip.antiAlias,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  const CustomPaint(painter: DotGrid()),
                  Padding(padding: const EdgeInsets.all(10), child: photo()),
                  Positioned(
                    left: 5,
                    bottom: 4,
                    child: IconButton.filledTonal(
                      tooltip: tr('تكبير', 'Zoom'),
                      onPressed: ready ? zoom : null,
                      icon: const Icon(Icons.fullscreen),
                    ),
                  ),
                ],
              ),
            ),
            if (item['soft'] == true)
              hint(
                tr(
                  'راجع وضوح الأرقام قبل الحفظ.',
                  'Check small details before saving.',
                ),
              ),
            if (blocked)
              Text(
                tr(
                  'تغيّر القص. أعد تحديد منطقة الحجب قبل الحفظ.',
                  'Redraw the mask after cropping.',
                ),
              ),
            gap(10),
            SizedBox(
              height: 69,
              child: ListView.separated(
                scrollDirection: Axis.horizontal,
                itemCount: presets.length,
                separatorBuilder: (_, _) => gap(7),
                itemBuilder: (c, pos) {
                  final i = const [0, 1, 2, 3, 4, 6, 5, 7, 8][pos];
                  return Semantics(
                    selected: preset == i,
                    button: true,
                    child: InkWell(
                      borderRadius: BorderRadius.circular(12),
                      onTap: () => adjust(i),
                      child: SizedBox(
                        width: (MediaQuery.sizeOf(context).width - 70) / 7,
                        child: Column(
                          children: [
                            Container(
                              height: 38,
                              width: 68,
                              padding: const EdgeInsets.all(3),
                              clipBehavior: Clip.antiAlias,
                              decoration: BoxDecoration(
                                color: app.fill,
                                borderRadius: BorderRadius.circular(12),
                                border: Border.all(
                                  color: preset == i ? app.color : app.line,
                                  width: 2,
                                ),
                              ),
                              child: i < samples.length
                                  ? ClipRRect(
                                      borderRadius: BorderRadius.circular(7),
                                      child: Image.memory(
                                        samples[i],
                                        fit: BoxFit.cover,
                                      ),
                                    )
                                  : const Icon(Icons.image_outlined),
                            ),
                            gap(4),
                            FittedBox(
                              fit: BoxFit.scaleDown,
                              child: Text(
                                presetTitles[i],
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: 10,
                                  color: preset == i ? app.color : app.sub,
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
            SizedBox(
              height: 63,
              child: ListView(
                scrollDirection: Axis.horizontal,
                children: [
                  for (int i = 0; i < tools.length; i++)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(end: 7),
                      child: Material(
                        color: tool == i
                            ? app.color.withValues(alpha: .19)
                            : app.surface,
                        borderRadius: BorderRadius.circular(13),
                        child: InkWell(
                          onTap: () => setState(() => tool = i),
                          borderRadius: BorderRadius.circular(13),
                          child: Container(
                            width: (MediaQuery.sizeOf(context).width - 70) / 6,
                            padding: const EdgeInsets.symmetric(horizontal: 2),
                            child: Column(
                              mainAxisAlignment: MainAxisAlignment.center,
                              children: [
                                Icon(
                                  tools[i],
                                  color: tool == i ? app.color : app.sub,
                                ),
                                gap(5),
                                FittedBox(
                                  fit: BoxFit.scaleDown,
                                  child: Text(
                                    app.english
                                        ? filters[i]
                                        : const [
                                            'السكنر',
                                            'الظلال',
                                            'الغشاوة',
                                            'البقع',
                                            'الألوان',
                                            'الوضوح',
                                          ][i],
                                    style: TextStyle(
                                      fontSize: 12,
                                      color: tool == i ? app.color : app.sub,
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
              ),
            ),
            Row(
              children: [
                Text(filters[tool]),
                Expanded(
                  child: Slider(
                    value: strength[tool].toDouble(),
                    max: 100,
                    divisions: 100,
                    onChangeStart: (_) => checkpoint(),
                    onChanged: (v) => setState(() {
                      dirty = true;
                      preset = -1;
                      strength[tool] = v.round();
                      preview();
                    }),
                  ),
                ),
                Text('${strength[tool]}%'),
              ],
            ),
            FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                children: [
                  TextButton.icon(
                    onPressed: ready ? redact : null,
                    icon: const Icon(Icons.visibility_off_outlined),
                    label: Text(tr('حجب بيانات', 'Redact')),
                  ),
                  TextButton.icon(
                    onPressed: ready
                        ? () async {
                            if (await quality({...item, ...rendered!}) &&
                                mounted)
                              leave('replace');
                          }
                        : null,
                    icon: const Icon(Icons.fact_check_outlined),
                    label: Text(tr('فحص', 'Check')),
                  ),
                  TextButton.icon(
                    onPressed: ready ? export : null,
                    icon: const Icon(Icons.download),
                    label: Text(tr('تنزيل', 'JPG')),
                  ),
                  IconButton(
                    tooltip: tr('تراجع', 'Undo'),
                    onPressed: past.isEmpty
                        ? null
                        : () => restore(past, future),
                    icon: const Icon(Icons.undo),
                  ),
                  IconButton(
                    tooltip: tr('إعادة', 'Redo'),
                    onPressed: future.isEmpty
                        ? null
                        : () => restore(future, past),
                    icon: const Icon(Icons.redo),
                  ),
                ],
              ),
            ),
          ],
        ),
        bottomNavigationBar: bar([
          Expanded(
            flex: 3,
            child: action(
              Icons.done,
              tr('حفظ التعديلات', 'Save'),
              ready ? save : null,
              main: true,
            ),
          ),
          gap(8),
          Expanded(
            flex: 2,
            child: action(Icons.crop, tr('ضبط الحواف', 'Crop'), () {
              item.addAll(args());
              item['dirty'] = dirty || item['dirty'] == true;
              Navigator.pop(context, 'crop');
            }),
          ),
        ]),
      ),
    );
  }
}

class Reveal extends CustomClipper<Rect> {
  final double fraction;
  Reveal(this.fraction);
  @override
  Rect getClip(Size size) =>
      Rect.fromLTWH(0, 0, size.width * fraction, size.height);
  @override
  bool shouldReclip(Reveal old) => fraction != old.fraction;
}

Widget maskLayer(List<Rect> masks) => IgnorePointer(
  child: LayoutBuilder(
    builder: (c, box) => Stack(
      children: [
        for (final m in masks)
          Positioned(
            left: box.maxWidth * m.left,
            top: box.maxHeight * m.top,
            width: box.maxWidth * m.width,
            height: box.maxHeight * m.height,
            child: const ColoredBox(color: Colors.black),
          ),
      ],
    ),
  ),
);

class MaskEditor extends StatefulWidget {
  final Data result;
  final List<Rect> initial;
  const MaskEditor(this.result, this.initial, {super.key});
  @override
  State<MaskEditor> createState() => _MaskEditorState();
}

class _MaskEditorState extends State<MaskEditor> {
  late final masks = [...widget.initial];
  Offset? start;
  Rect? current;
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: heading(tr('حجب بيانات', 'Redact')),
      actions: [
        IconButton(
          onPressed: masks.isEmpty
              ? null
              : () => setState(() => masks.removeLast()),
          icon: const Icon(Icons.undo),
        ),
      ],
    ),
    body: Padding(
      padding: const EdgeInsets.all(14),
      child: Column(
        children: [
          hint(
            tr(
              'اسحب فوق البيانات الحساسة. سيظهر الحجب في الصورة وملف PDF، ويبقى الأصل في الأرشيف والنسخة الاحتياطية.',
              'Drag across sensitive details. Exports are masked. Originals remain in storage and backups.',
            ),
          ),
          Expanded(
            child: Center(
              child: AspectRatio(
                aspectRatio: widget.result['ratio'],
                child: LayoutBuilder(
                  builder: (c, box) {
                    Offset norm(Offset p) => Offset(
                      (p.dx / box.maxWidth).clamp(0, 1),
                      (p.dy / box.maxHeight).clamp(0, 1),
                    );
                    return GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onPanDown: (d) => start = norm(d.localPosition),
                      onPanUpdate: (d) => setState(
                        () => current = Rect.fromPoints(
                          start!,
                          norm(d.localPosition),
                        ),
                      ),
                      onPanEnd: (_) => setState(() {
                        if (current != null &&
                            current!.width > .005 &&
                            current!.height > .005 &&
                            masks.length < 64)
                          masks.add(current!);
                        current = null;
                      }),
                      onPanCancel: () => setState(() => current = null),
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          Image.memory(
                            widget.result['after'],
                            fit: BoxFit.fill,
                          ),
                          maskLayer([...masks, ?current]),
                        ],
                      ),
                    );
                  },
                ),
              ),
            ),
          ),
        ],
      ),
    ),
    bottomNavigationBar: bar([
      Expanded(
        child: action(
          Icons.check,
          tr('تطبيق الحجب', 'Apply'),
          () => Navigator.pop(context, masks),
          main: true,
        ),
      ),
    ]),
  );
}
