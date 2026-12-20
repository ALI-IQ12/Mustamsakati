part of 'main.dart';

List<double> flatten(List<Offset> q) => [
  for (final p in q) ...[p.dx, p.dy],
];
double areaOf(List<Offset> q) {
  double sum = 0;
  for (int i = 0; i < 4; i++) {
    final a = q[i], b = q[(i + 1) % 4];
    sum += a.dx * b.dy - b.dx * a.dy;
  }
  return sum.abs() / 2;
}

bool sameBounds(List<Offset> a, List<Offset> b, double tolerance) =>
    List.generate(4, (i) => (a[i] - b[i]).distance).every((d) => d < tolerance);
Future<bool> abandon() => confirm(
  tr('الخروج دون حفظ؟', 'Leave without saving?'),
  tr('ستفقد التعديلات غير المحفوظة.', 'Unsaved edits will be lost.'),
  tr('خروج', 'Leave'),
  danger: true,
);

Future<void> replacePhoto(Data item) async {
  final d = app.docs.where((d) => d.id == item['id']).firstOrNull;
  if (app.options['draft'] != null) await clearDraft();
  await acquire(item['category'], 'choose', existing: d, index: item['index']);
}

Future<void> offerBack(Doc d) async {
  final source = await sheet<String>(
    () => tr('إضافة الوجه الخلفي', 'Add reverse side'),
    (c) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        hint(d.name),
        gap(),
        action(
          Icons.photo_camera_outlined,
          tr('التقاط صورة', 'Camera'),
          () => Navigator.pop(c, 'camera'),
          main: true,
        ),
        gap(),
        action(
          Icons.photo_library_outlined,
          tr('اختيار من المعرض', 'Gallery'),
          () => Navigator.pop(c, 'gallery'),
        ),
        TextButton(
          onPressed: () => Navigator.pop(c),
          child: Text(tr('لاحقًا', 'Later')),
        ),
      ],
    ),
  );
  if (source != null) await acquire(d.category, source, existing: d);
}

Future<void> batchMenu() async {
  final s = await sheet<String>(
    () => tr('عدة بطاقات', 'Multiple cards'),
    (c) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        hint(
          tr(
            'اترك فراغًا بين البطاقات على سطح مختلف اللون. يمكنك مراجعة كل بطاقة قبل حفظها.',
            'Separate cards on a contrasting surface. Review each crop before saving.',
          ),
        ),
        gap(),
        action(
          Icons.photo_camera_outlined,
          tr('التقاط صورة', 'Capture one photo'),
          () => Navigator.pop(c, 'camera'),
          main: true,
        ),
        gap(),
        action(
          Icons.collections_outlined,
          tr('صورة من المعرض', 'One gallery photo'),
          () => Navigator.pop(c, 'gallery'),
        ),
        tile(
          Icons.photo_library_outlined,
          tr('استيراد عدة صور', 'Import multiple photos'),
          () => Navigator.pop(c, 'multi'),
        ),
        tile(
          Icons.auto_awesome_motion,
          tr('تجربة بطاقتين معًا', 'Try two sample cards'),
          () => Navigator.pop(c, 'demo'),
        ),
      ],
    ),
  );
  if (s == 'multi') {
    await beginScan('multi');
  } else if (s == 'demo') {
    final path = await samplePath('pair');
    if (path == null) return;
    try {
      await extractCards(path, false, demo: true);
    } finally {
      await invoke('discard', {'path': path});
    }
  } else if (s != null) {
    await acquire(types.first, s, split: true);
  }
}

bool isDuplicate(Data d) => app.active.any((doc) => doc.id == d['duplicate']);
List<Doc> missingBack(String type) => app.active
    .where((d) => d.card && d.category == type && d.pages.length == 1)
    .toList();

Widget chooseType(String value, ValueChanged<String> changed) =>
    DropdownButtonFormField<String>(
      key: ValueKey(value),
      initialValue: value,
      isExpanded: true,
      decoration: InputDecoration(
        labelText: tr('نوع المستمسك', 'Document type'),
      ),
      items: [
        for (final t in {...types, value})
          DropdownMenuItem(
            value: t,
            child: Text(localTitle(t), overflow: TextOverflow.ellipsis),
          ),
      ],
      onChanged: (v) {
        if (v != null) changed(v);
      },
    );

Future<bool> reviewType(Data d, bool guess) async {
  String category = guess ? types[d['suggest'] ?? 0] : d['category'];
  final duplicate = app.active
      .where((doc) => doc.id == d['duplicate'])
      .firstOrNull;
  if (guess && duplicate != null) category = duplicate.category;
  Doc? target;
  final ok = await sheet<bool>(
    () => tr('مراجعة الاقتراح', 'Review suggestion'),
    (c) => StatefulBuilder(
      builder: (c, update) {
        final targets = missingBack(category);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Image.memory(d['image'], height: 150),
            if (duplicate != null)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 10),
                child: Text(
                  tr(
                    'صورة مشابهة في «${duplicate.name}». تأكد قبل إضافتها مرتين.',
                    'Possible duplicate in ${duplicate.name}. Check before adding again.',
                  ),
                  style: TextStyle(
                    color: app.dark ? Colors.amber.shade200 : Colors.brown,
                  ),
                ),
              ),
            hint(
              tr(
                'تقدير من الشكل والألوان. ${isCard(category) ? (d['reverse'] == true ? 'الوجه المرجّح الخلفي' : 'الوجه المرجّح الأمامي') : ''} راجع الاختيار.',
                'Estimate based on shape and colors. Check type and side.',
              ),
            ),
            gap(),
            chooseType(
              category,
              (v) => update(() {
                category = v;
                target = null;
              }),
            ),
            if (targets.isNotEmpty) ...[
              gap(),
              DropdownButtonFormField<String>(
                key: ValueKey('link-$category'),
                initialValue: target?.id ?? '',
                isExpanded: true,
                items: [
                  DropdownMenuItem(
                    value: '',
                    child: Text(tr('مستمسك جديد', 'New document')),
                  ),
                  for (final doc in targets)
                    DropdownMenuItem(
                      value: doc.id,
                      child: Text(
                        '${doc.face(1)} · ${doc.name} · ${targets.indexOf(doc) + 1}',
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                ],
                onChanged: (v) => update(
                  () => target = targets.where((it) => it.id == v).firstOrNull,
                ),
              ),
            ],
            gap(),
            action(
              Icons.crop,
              tr('متابعة إلى القص', 'Review edges'),
              () => Navigator.pop(c, true),
              main: true,
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(tr('إلغاء', 'Cancel')),
            ),
          ],
        );
      },
    ),
  );
  if (ok != true) return false;
  d.addAll({
    'category': category,
    'title': target?.title ?? category,
    'id': target?.id,
    'card': isCard(category),
  });
  return true;
}

Future<Map<int, String>?> selectRegions(
  Data d,
  List<List<Offset>> choices,
  int turns,
  bool multi,
) async {
  final shots = await work(
    () async => List.from(
      await invoke('choices', {
        'source': d['source'],
        'turns': turns,
        'quads': choices.map(flatten).toList(),
      }),
    ),
  );
  if (shots == null) return null;
  final selected = <int, String>{
    for (int i = 0; i < shots.length; i++) i: types[shots[i]['suggest'] ?? 0],
  };
  return sheet<Map<int, String>>(
    () => multi
        ? tr('البطاقات المكتشفة', 'Detected cards')
        : tr('اقتراحات القص', 'Crop suggestions'),
    (c) => StatefulBuilder(
      builder: (c, update) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          hint(
            multi
                ? tr(
                    'اختر البطاقات وأنواعها. ستراجع حدود كل صورة قبل حفظها.',
                    'Select cards and types to review in sequence.',
                  )
                : tr(
                    'اختر الإطار الذي يُظهر الحواف الأربع.',
                    'Choose a frame with all four edges.',
                  ),
          ),
          gap(),
          if (!multi)
            LayoutBuilder(
              builder: (c, box) => Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  for (int i = 0; i < shots.length; i++)
                    SizedBox(
                      width: (box.maxWidth - 10) / 2,
                      child: Material(
                        color: app.fill,
                        borderRadius: BorderRadius.circular(16),
                        child: InkWell(
                          onTap: () => Navigator.pop(c, {i: types.first}),
                          child: Padding(
                            padding: const EdgeInsets.all(8),
                            child: Column(
                              children: [
                                Image.memory(
                                  shots[i]['image'],
                                  height: 94,
                                  fit: BoxFit.contain,
                                ),
                                gap(5),
                                Text(
                                  sameBounds(choices[i], fullQuad, .01)
                                      ? tr('صورة كاملة', 'Full photo')
                                      : tr(
                                          'اقتراح ${i + 1}',
                                          'Option ${i + 1}',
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
            )
          else ...[
            for (int i = 0; i < shots.length; i++) ...[
              panel(
                Column(
                  children: [
                    Row(
                      children: [
                        Checkbox(
                          value: selected.containsKey(i),
                          onChanged: (yes) => update(() {
                            if (yes == true) {
                              selected[i] = types[shots[i]['suggest'] ?? 0];
                            } else {
                              selected.remove(i);
                            }
                          }),
                        ),
                        Expanded(
                          child: Image.memory(shots[i]['image'], height: 96),
                        ),
                      ],
                    ),
                    if (selected.containsKey(i)) ...[
                      gap(),
                      chooseType(
                        selected[i]!,
                        (v) => update(() => selected[i] = v),
                      ),
                    ],
                  ],
                ),
                color: app.fill,
              ),
              gap(),
            ],
            action(
              Icons.check,
              tr('إضافة المحدد', 'Review selected'),
              selected.isEmpty ? null : () => Navigator.pop(c, selected),
              main: true,
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, <int, String>{}),
              child: Text(tr('قص بطاقة يدويًا', 'Crop one manually')),
            ),
          ],
        ],
      ),
    ),
  );
}

Future<void> extractCards(String path, bool camera, {bool demo = false}) async {
  final args = <String, dynamic>{
    'id': null,
    'category': types[0],
    'title': types[0],
    'index': -1,
    'source': path,
    'camera': camera,
    'card': true,
    'split': true,
  };
  final data = await work(() => analyzeImage(args));
  if (data == null) return;
  final cards = [
    for (final q in data['cards'] ?? [])
      if (valid(decodeQuad(q))) decodeQuad(q),
  ];
  if (cards.length < 2)
    notify(
      tr(
        'لم أجد بطاقتين منفصلتين. راجع الحدود أو جرّب خلفية مختلفة.',
        'Could not separate two cards. Check edges or try another background.',
      ),
    );
  if (cards.isEmpty) cards.add(decodeQuad(data['auto']));
  final picked = await selectRegions(data, cards, 0, true);
  if (picked == null) return;
  if (picked.isEmpty) {
    picked[0] = types.first;
    cards[0] = fullQuad;
  }
  var step = 0;
  for (final i in picked.keys.toList()..sort()) {
    final category = picked[i]!;
    final saved = await page<Doc>(
      Editor({
        ...args,
        ...data,
        'title': category,
        'category': category,
        'quad': flatten(cards[i]),
        'auto': flatten(cards[i]),
        'proposals': [],
        'alternate': flatten(cards[i]),
      }, '${++step}/${picked.length}'),
    );
    if (saved == null) break;
    if (demo) {
      app.set('demo', [...app.ids('demo'), saved.id]);
    }
    app.selected.add(saved.id);
    await app.load();
  }
}

Future<bool> quality(Data m) async {
  final sharp = m['clarity'], light = m['lighting'];
  return await sheet<bool>(
        () => tr('فحص الصورة', 'Image quality'),
        (c) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (label, score) in [
              (tr('الوضوح', 'Clarity'), sharp),
              (tr('توازن الإضاءة', 'Lighting'), light),
            ]) ...[
              Row(
                children: [
                  Expanded(child: Text(label)),
                  Text(
                    score == null ? '—' : '$score / 100',
                    textDirection: TextDirection.ltr,
                  ),
                ],
              ),
              gap(7),
              LinearProgressIndicator(
                value: (score ?? 0) / 100,
                minHeight: 6,
                borderRadius: BorderRadius.circular(6),
              ),
              gap(16),
            ],
            hint(
              m['glare'] == true
                  ? tr(
                      'انعكاس محتمل، غيّر زاوية الإضاءة.',
                      'Possible glare. Adjust the light.',
                    )
                  : tr('لم يُرصد وهج قوي.', 'No strong glare detected.'),
            ),
            hint(
              m['uncertain'] == true
                  ? tr('راجع الحواف الأربع.', 'Check all four edges.')
                  : tr(
                      'تأكد من ظهور المستمسك كاملًا.',
                      'Check that the entire document is visible.',
                    ),
            ),
            if (m['blue'] == true)
              hint(
                tr(
                  'ميل أزرق محتمل. جرّب توازن اللون.',
                  'Possible blue cast. Try color balance.',
                ),
              ),
            gap(),
            hint(
              tr(
                'تقدير محلي. راجع الأرقام والتفاصيل بنفسك.',
                'Local estimate. Check fine details yourself.',
              ),
            ),
            gap(),
            action(
              Icons.done,
              tr('متابعة', 'Continue'),
              () => Navigator.pop(c, false),
              main: true,
            ),
            gap(),
            action(
              Icons.cameraswitch_outlined,
              tr('استبدال الصورة', 'Replace image'),
              () => Navigator.pop(c, true),
            ),
          ],
        ),
      ) ??
      false;
}
