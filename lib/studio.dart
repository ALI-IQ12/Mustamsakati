part of 'main.dart';

Future<void> designPicker() =>
    sheet(() => tr('تصميم الواجهة', 'Interface design'), (c) {
      void more(VoidCallback go) {
        Navigator.pop(c);
        go();
      }

      final labels = [
        (tr('عصري', 'Modern'), tr('يشم هادئ ومساحات مريحة', 'Jade · spacious')),
        (
          tr('احترافي', 'Professional'),
          tr('أدوات مباشرة وشبكة دقيقة', 'Blue · precise grid'),
        ),
        (
          tr('فاخر', 'Luxury'),
          tr('كحلي وذهبي وتفاصيل ناعمة', 'Midnight · gold accents'),
        ),
      ];
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (int i = 0; i < 3; i++) ...[
            Material(
              color: app.design == i ? app.tint : app.fill,
              shape: RoundedRectangleBorder(
                side: BorderSide(
                  color: app.design == i ? app.color : Colors.transparent,
                ),
                borderRadius: BorderRadius.circular(17),
              ),
              clipBehavior: Clip.antiAlias,
              child: InkWell(
                onTap: () {
                  tapFeedback();
                  app.options['accent'] = [2, 0, 4][i];
                  app.set('design', i);
                  Navigator.pop(c);
                },
                child: Padding(
                  padding: const EdgeInsets.all(12),
                  child: Row(
                    children: [
                      Container(
                        width: 64,
                        height: 52,
                        padding: const EdgeInsets.all(5),
                        decoration: BoxDecoration(
                          color: Colors.white,
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Column(
                          children: [
                            Container(
                              height: 25,
                              decoration: BoxDecoration(
                                borderRadius: BorderRadius.circular(
                                  i == 1 ? 1 : 5,
                                ),
                                gradient: LinearGradient(
                                  colors: const [
                                    [Color(0xff0a544b), Color(0xff34b9a1)],
                                    [Color(0xff142850), Color(0xff607bef)],
                                    [Color(0xff251a33), Color(0xffa57d42)],
                                  ][i],
                                ),
                              ),
                            ),
                            gap(4),
                            Row(
                              children: [
                                for (int j = 0; j < 2; j++)
                                  Expanded(
                                    child: Container(
                                      height: 13,
                                      margin: const EdgeInsets.symmetric(
                                        horizontal: 1,
                                      ),
                                      decoration: BoxDecoration(
                                        color: Color(
                                          const [
                                            0xffc8e2e1,
                                            0xffa9baff,
                                            0xffffdfb2,
                                          ][i],
                                        ),
                                        borderRadius: BorderRadius.circular(3),
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          ],
                        ),
                      ),
                      gap(),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            heading(labels[i].$1, size: 16),
                            hint(labels[i].$2),
                          ],
                        ),
                      ),
                      Icon(
                        i == app.design
                            ? Icons.check_circle_outline
                            : Icons.arrow_forward_ios,
                        size: i == app.design ? 20 : 14,
                        color: i == app.design ? app.color : app.ink,
                      ),
                    ],
                  ),
                ),
              ),
            ),
            gap(10),
          ],
          tile(
            Icons.dark_mode_outlined,
            tr('الوضع الليلي الأسود', 'Black night mode'),
            () {
              app.dark = !app.dark;
              app.persist();
            },
            end: Switch(
              value: app.dark,
              onChanged: (v) {
                app.dark = v;
                app.persist();
              },
            ),
          ),
          tile(
            Icons.palette_outlined,
            tr('الألوان والخط والأيقونة', 'Colors, font and icon'),
            () => more(appearance),
          ),
          tile(
            Icons.info_outline,
            tr('عن مستمسكاتي ومحرك المسح', 'About the scanner'),
            () => more(aboutStudio),
          ),
          gap(10),
          action(
            Icons.check,
            tr('تم', 'Done'),
            () => Navigator.pop(c),
            main: true,
          ),
        ],
      );
    });

Widget documentPanel(Doc d) {
  final on = app.selected.contains(d.id), pro = app.design == 1;
  void toggle() {
    tapFeedback();
    if (!app.selected.remove(d.id)) app.selected.add(d.id);
    app.persist();
  }

  Widget face(int i) {
    final missing = i >= d.pages.length;
    final label = Row(
      mainAxisAlignment: MainAxisAlignment.center,
      mainAxisSize: MainAxisSize.min,
      children: [
        glyph('square-pen', size: 13, color: pro ? Colors.white : app.color),
        gap(4),
        fitLabel(
          d.face(i),
          size: 11,
          color: pro ? Colors.white : app.sub,
          bold: false,
        ),
      ],
    );
    return InkWell(
      onTap: () => missing ? addFace(d) : editDoc(d, i),
      child: Column(
        children: [
          AspectRatio(
            key: ValueKey("face-${d.id}-$i"),
            aspectRatio: d.card ? 1.586 : 1.28,
            child: missing
                ? CustomPaint(
                    painter: DashBorder(app.color.withValues(alpha: .58)),
                    child: Container(
                      padding: const EdgeInsets.all(6),
                      decoration: BoxDecoration(
                        color: app.tint,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            glyph('image-plus', size: 23, color: app.color),
                            gap(5),
                            fitLabel(
                              tr('أضف الوجه الخلفي', 'Add back'),
                              color: app.color,
                              size: 13,
                            ),
                          ],
                        ),
                      ),
                    ),
                  )
                : ClipRRect(
                    borderRadius: BorderRadius.circular(11),
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        ColoredBox(
                          color: app.fill,
                          child: app.private
                              ? Icon(
                                  Icons.visibility_off_outlined,
                                  color: app.sub,
                                )
                              : Image.file(
                                  File(d.pages[i]),
                                  cacheWidth: 540,
                                  fit: d.card ? BoxFit.fill : BoxFit.contain,
                                  errorBuilder: (_, _, _) =>
                                      const Icon(Icons.broken_image_outlined),
                                ),
                        ),
                        if (pro)
                          PositionedDirectional(
                            bottom: 5,
                            start: 6,
                            child: Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 7,
                                vertical: 3,
                              ),
                              decoration: BoxDecoration(
                                color: Colors.black87,
                                borderRadius: BorderRadius.circular(7),
                              ),
                              child: label,
                            ),
                          ),
                      ],
                    ),
                  ),
          ),
          if (!pro && !missing) ...[gap(5), FittedBox(child: label)],
        ],
      ),
    );
  }

  return Container(
    decoration: studioPanel(),
    clipBehavior: Clip.antiAlias,
    child: Container(
      decoration: BoxDecoration(
        border: pro && on
            ? BorderDirectional(start: BorderSide(width: 3, color: app.color))
            : null,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 12),
      child: Column(
        children: [
          Row(
            children: [
              Semantics(
                checked: on,
                child: InkWell(
                  onTap: toggle,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(
                      top: 6,
                      bottom: 6,
                      end: 10,
                    ),
                    child: Container(
                      width: 21,
                      height: 21,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(
                          app.design == 2 ? 12 : 7,
                        ),
                        color: on ? app.color : null,
                        border: Border.all(color: on ? app.color : app.sub),
                      ),
                      child: on
                          ? Icon(
                              Icons.check,
                              size: 17,
                              color: app.dark ? Colors.black : Colors.white,
                            )
                          : null,
                    ),
                  ),
                ),
              ),
              Expanded(
                child: InkWell(
                  onTap: () => editDoc(d, 0),
                  child: Text(
                    d.name,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontWeight: FontWeight.bold,
                      fontSize: 16,
                    ),
                  ),
                ),
              ),
              if (copies(d) > 1)
                tag('×${copies(d)}', app.sub)
              else if (app.ids('demo').contains(d.id) && app.scale <= 110)
                tag(tr('نموذج', 'Demo'), app.sub),
              gap(5),
              FutureBuilder<List<Data>>(
                future: inspectDoc(d),
                builder: (c, s) {
                  final v = s.data?.firstOrNull?['score'];
                  return InkWell(
                    onTap: () => qualitySheet(d),
                    child: tag(
                      v == null ? '…' : '$v٪',
                      v != null && v < 65 ? Colors.orange : app.color,
                      symbol: 'chart-no-axes-column-increasing',
                    ),
                  );
                },
              ),
              IconButton(
                tooltip: tr('خيارات المستمسك', 'Document options'),
                onPressed: () => docMenu(d),
                icon: Icon(Icons.more_horiz, color: app.sub, size: 21),
                padding: EdgeInsets.zero,
                constraints: const BoxConstraints.tightFor(
                  width: 32,
                  height: 34,
                ),
                style: IconButton.styleFrom(
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
              ),
            ],
          ),
          gap(10),
          for (int i = 0; i < d.pages.length; i += 2) ...[
            if (i > 0) gap(9),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: face(i)),
                if (i + 1 < d.pages.length || i == 0 && d.card) ...[
                  gap(10),
                  Expanded(child: face(i + 1)),
                ],
              ],
            ),
          ],
        ],
      ),
    ),
  );
}

final _checks = <String, Future<List<Data>>>{};
Future<List<Data>> inspectDoc(Doc d) => _checks.putIfAbsent(d.id, () async {
  try {
    return (await invoke('inspectDoc', {'id': d.id}) as List)
        .map(asMap)
        .toList();
  } catch (_) {
    return [];
  }
});
Future<void> qualitySheet(Doc d) async {
  final all = await inspectDoc(d);
  if (all.isEmpty) {
    notify(tr('تعذّر فحص الصورة', 'No image data'));
    return;
  }
  int i = 0;
  await sheet(
    () => tr('فحص جودة الصورة', 'Quality check'),
    (c) => StatefulBuilder(
      builder: (c, set) {
        final data = all[i];
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (all.length > 1)
              Wrap(
                spacing: 9,
                children: [
                  for (int k = 0; k < all.length; k++)
                    ChoiceChip(
                      label: Text(d.face(k)),
                      selected: i == k,
                      onSelected: (_) => set(() => i = k),
                    ),
                ],
              ),
            gap(),
            panel(
              Row(
                children: [
                  Expanded(
                    flex: 3,
                    child: AspectRatio(
                      aspectRatio: (data['ratio'] as num).toDouble(),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(9),
                        child: Stack(
                          fit: StackFit.expand,
                          children: [
                            if (!app.private)
                              Image.file(
                                File(d.pages[i]),
                                cacheWidth: 660,
                                fit: BoxFit.fill,
                              )
                            else
                              const Icon(Icons.visibility_off_outlined),
                            if (!app.private)
                              LayoutBuilder(
                                builder: (c, b) => Stack(
                                  children: [
                                    for (final k
                                        in (data['zones'] as List).cast<int>())
                                      Positioned(
                                        left: b.maxWidth * (k % 4) / 4,
                                        top: b.maxHeight * (k ~/ 4) / 3,
                                        width: b.maxWidth / 4,
                                        height: b.maxHeight / 3,
                                        child: Container(
                                          decoration: BoxDecoration(
                                            color: Colors.orange.withValues(
                                              alpha: .24,
                                            ),
                                            border: Border.all(
                                              color: Colors.orange,
                                            ),
                                          ),
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  gap(),
                  Expanded(
                    child: Column(
                      children: [
                        fitLabel(
                          '${data['score']}',
                          size: 27,
                          color: app.color,
                        ),
                        hint('/ 100'),
                      ],
                    ),
                  ),
                ],
              ),
              color: app.fill,
            ),
            gap(),
            hint(
              data['glare'] == true
                  ? tr(
                      'تحقّق من الانعكاس في المناطق المضيئة',
                      'Check reflections',
                    )
                  : data['clarity'] < 60
                  ? tr(
                      'التفاصيل ضعيفة. جرّب إعادة الالتقاط',
                      'Try retaking this photo',
                    )
                  : data['lighting'] < 80
                  ? tr('الإضاءة غير متساوية', 'Uneven light')
                  : tr('التفاصيل واضحة', 'Good detail'),
            ),
            for (final (key, label) in [
              ('clarity', tr('الوضوح', 'Clarity')),
              ('lighting', tr('الإضاءة', 'Lighting')),
              ('crop', tr('القص', 'Crop')),
            ])
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 8),
                child: Row(
                  children: [
                    SizedBox(width: 77, child: Text(label)),
                    Expanded(
                      child: LinearProgressIndicator(
                        value: data[key] / 100,
                        borderRadius: BorderRadius.circular(5),
                      ),
                    ),
                    gap(9),
                    SizedBox(width: 49, child: fitLabel('${data[key]}٪')),
                  ],
                ),
              ),
            panel(
              hint(
                tr(
                  'القياسات تقديرية. يشير البرتقالي لمناطق قد تحتاج مراجعة. تأكّد من وضوح الأرقام والأختام.',
                  'Estimates only. Check highlighted areas, numbers and seals.',
                ),
              ),
              color: app.fill,
            ),
            gap(),
            action(Icons.edit_outlined, tr('تعديل الصورة', 'Edit image'), () {
              Navigator.pop(c);
              editDoc(d, i);
            }, main: true),
          ],
        );
      },
    ),
  );
}

Future<void> aboutStudio() async {
  var stats = asMap(await invoke('engine'));
  String result = '';
  await sheet(
    () => tr('عن مستمسكاتي', 'About Mustamsakati'),
    (c) => StatefulBuilder(
      builder: (c, set) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Center(child: logo(app.icon, 64)),
          gap(),
          Center(child: heading('مستمسكاتي 4.0')),
          gap(),
          for (final (key, name) in [
            ('lite', 'LiteRT · BoundaryRanker'),
            ('cv', 'OpenCV · 4.12'),
          ])
            tile(
              stats[key] == true
                  ? Icons.check_circle_outline
                  : Icons.warning_amber,
              name,
              () {},
              sub: stats[key] == true
                  ? tr('متاح محليًا', 'Ready on device')
                  : tr('يعمل البديل المحلي', 'Local fallback'),
            ),
          hint(
            tr(
              'يستخرج OpenCV حدودًا محتملة ويرتّب النموذج الاقتراحات على هاتفك. راجع الزوايا قبل الحفظ.',
              'OpenCV proposes edges. LiteRT ranks candidates on your phone. Review the corners before saving.',
            ),
          ),
          gap(),
          if (result.isNotEmpty) panel(Text(result)),
          gap(),
          action(
            Icons.speed,
            tr('اختبار المحرك على النماذج', 'Test on samples'),
            () async {
              final before = stats['runs'] as int;
              int n = 0, total = 0;
              for (final id in ['00', '01', '10']) {
                final path = await samplePath(id);
                if (path == null) continue;
                try {
                  final sw = Stopwatch()..start();
                  final r = await work(
                    () => analyzeImage({
                      'source': path,
                      'card': true,
                      'index': -1,
                      'camera': false,
                    }),
                  );
                  total += sw.elapsedMilliseconds;
                  if (r != null && r['uncertain'] == false) n++;
                } finally {
                  await invoke('discard', {'path': path});
                }
              }
              stats = asMap(await invoke('engine'));
              if (c.mounted)
                set(
                  () => result = tr(
                    'حدود موثوقة في $n من 3 · متوسط ${total ~/ 3} مللي ثانية · ${stats['runs'] - before} استدلال LiteRT',
                    'Confident $n/3 · mean ${total ~/ 3} ms · ${stats['runs'] - before} LiteRT inferences',
                  ),
                );
            },
          ),
          gap(),
          action(
            Icons.check,
            tr('تم', 'Done'),
            () => Navigator.pop(c),
            main: true,
          ),
        ],
      ),
    ),
  );
}

Future<void> manageStorage() async {
  final stats = asMap(await invoke('storage'));
  await sheet(
    () => tr('إدارة التخزين', 'Storage'),
    (c) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (key, title, icon) in [
          ('docs', tr('المستمسكات والأصول', 'Originals'), Icons.image_outlined),
          ('pdfs', tr('ملفات PDF', 'PDFs'), Icons.picture_as_pdf_outlined),
          (
            'temp',
            tr('ملفات مؤقتة', 'Temporary files'),
            Icons.cleaning_services_outlined,
          ),
        ])
          tile(
            icon,
            title,
            () {},
            end: Text('${(stats[key] / 1048576).toStringAsFixed(1)} MB'),
          ),
        hint(
          tr(
            'التنظيف يحذف ملفات النقل المؤقتة فقط ويحافظ على الأصول والمحفوظات والمسودة.',
            'Cleaning preserves documents, PDFs and draft.',
          ),
        ),
        gap(),
        action(
          Icons.cleaning_services_outlined,
          tr('تنظيف الملفات المؤقتة', 'Clear temporary files'),
          () async {
            Navigator.pop(c);
            await work(() => invoke('clean'));
            await manageStorage();
          },
        ),
        tile(Icons.delete_outline, tr('سلة المحذوفات', 'Trash'), () {
          Navigator.pop(c);
          libraryView('trash');
        }),
        if (app.options['draft'] != null)
          tile(Icons.delete_sweep, tr('حذف المسودة', 'Remove draft'), () {
            Navigator.pop(c);
            clearDraft();
          }, danger: true),
      ],
    ),
  );
}

Future<void> clearDraft() async {
  app.options.remove('draft');
  await app.persist();
  await invoke('clearDraft');
}

Future<void> stash(Data state) async {
  if (state['engine'] == null || app.options['draft'] != null) return;
  try {
    final path = await invoke('stash', {'source': state['source']});
    app.set('draft', {
      for (final k in [
        'category',
        'id',
        'index',
        'turns',
        'quad',
        'card',
        'title',
        'camera',
        'mode',
        'masks',
        'strength',
        'existing',
      ])
        k: state[k],
      'source': path,
    });
  } catch (_) {
    notify(tr('تعذّر حفظ المسودة', 'Could not save draft'));
  }
}

void updateDraft(Data values) {
  if (app.options['draft'] == null) return;
  app.set('draft', {
    ...asMap(app.options['draft']),
    for (final k in ['quad', 'turns', 'mode', 'strength', 'masks', 'redraw'])
      if (values.containsKey(k)) k: values[k],
  });
}

Future<void> recoverDraft() async {
  final draft = asMap(app.options['draft']);
  final data = await work(() => analyzeImage(draft));
  if (data == null) return;
  final saved = await page<Doc>(Editor({...data, ...draft}, ''));
  if (saved != null) {
    app.selected.add(saved.id);
    await app.load();
  }
  await clearDraft();
}
