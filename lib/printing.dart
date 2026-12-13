part of 'main.dart';

Data get printOptions => {
  'format': app.options['format'] ?? 'A4',
  'gap': app.options['gap'] ?? 6.0,
  'radius': app.options['radius'] ?? 3.18,
  'compact': app.options['compact'] ?? true,
  'guides': app.options['guides'] ?? false,
  'water': app.options['water'] ?? '',
  'layout': app.options['layout'] ?? 'MIXED',
};

Widget paperControls() {
  final opt = printOptions;
  final templates = asMap(app.options['templates'] ?? {});
  return Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Wrap(
        spacing: 10,
        children: [
          for (final f in ['A4', 'A5', 'Letter'])
            ChoiceChip(
              label: Text(f),
              selected: opt['format'] == f,
              onSelected: (_) => app.set('format', f),
            ),
        ],
      ),
      gap(8),
      hint(
        tr(
          'اطبع بالحجم الفعلي ١٠٠٪ للحفاظ على قياس البطاقة.',
          'Print at actual size (100%) to preserve dimensions.',
        ),
      ),
      for (final (k, n, max, steps) in [
        ('gap', tr('المسافة بين البطاقات', 'Card spacing'), 15.0, 30),
        ('radius', tr('استدارة الزوايا', 'Corner radius'), 9.0, 90),
      ]) ...[
        gap(),
        Row(
          children: [
            Expanded(child: Text(n)),
            Text('${(opt[k] as num).toStringAsFixed(2)} ${tr("مم", "mm")}'),
          ],
        ),
        Slider(
          value: (opt[k] as num).toDouble(),
          max: max,
          divisions: steps,
          onChanged: (v) {
            app.options[k] = v;
            app.refresh();
          },
          onChangeEnd: (_) => app.persist(),
        ),
      ],
      for (final (k, n) in [
        ('guides', tr('علامات القص', 'Cut marks')),
        (
          'compact',
          tr('جمع البطاقات المنفردة في صف', 'Pack single cards in rows'),
        ),
      ])
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(n),
          value: opt[k],
          onChanged: (v) {
            if (k == 'guides' && v && opt['gap'] < 1) app.options['gap'] = 1.0;
            app.set(k, v);
          },
        ),
      tile(
        Icons.branding_watermark_outlined,
        tr('علامة مائية اختيارية', 'Optional watermark'),
        () async {
          final value = await input(
            tr('العلامة المائية', 'Watermark'),
            initial: opt['water'],
            optional: true,
          );
          if (value != null)
            app.set('water', String.fromCharCodes(value.runes.take(44)));
        },
        sub: opt['water'].isEmpty ? tr('دون علامة', 'None') : opt['water'],
        end: const Icon(Icons.edit_outlined, size: 18),
      ),
      if (templates.isNotEmpty)
        Wrap(
          spacing: 8,
          children: [
            for (final name in templates.keys)
              InputChip(
                label: Text(name),
                onPressed: () {
                  app.options.addAll(asMap(templates[name]));
                  app.persist();
                },
                onDeleted: () {
                  templates.remove(name);
                  app.set('templates', templates);
                },
              ),
          ],
        ),
      TextButton.icon(
        onPressed: () async {
          final name = await input(tr('اسم القالب', 'Template name'));
          if (name != null) {
            templates[name] = printOptions;
            app.set('templates', templates);
          }
        },
        icon: const Icon(Icons.playlist_add_rounded),
        label: Text(tr('حفظ قالب الطباعة', 'Save print preset')),
      ),
      const Divider(),
    ],
  );
}

Future<void> paperSettings() => sheet(
  () => tr('خيارات الطباعة', 'Print settings'),
  (c) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      paperControls(),
      gap(8),
      for (final (value, label, desc) in [
        (
          'MIXED',
          tr('حسب نوع المستمسك', 'Automatic'),
          tr(
            'البطاقات بقياسها الطبيعي، والعقود على كامل الصفحة.',
            'Cards at actual size. Contracts fill a sheet.',
          ),
        ),
        (
          'CARD',
          tr('بطاقات متجاورة', 'Cards side by side'),
          tr(
            'قياس البطاقة القياسي 85.60 × 53.98 مم. تبقى العقود على صفحة مستقلة.',
            '85.60 × 53.98 mm. Official documents keep their own page.',
          ),
        ),
        (
          'A4',
          tr('كل صورة بصفحة', 'One image per page'),
          tr(
            'تكبير كل صورة مع الحفاظ على نسبها.',
            'Fit images to the page without distortion.',
          ),
        ),
      ])
        tile(
          Icons.description_outlined,
          label,
          () => app.set('layout', value),
          sub: desc,
          end: (app.options['layout'] ?? 'MIXED') == value
              ? Icon(Icons.check_circle, color: app.color)
              : null,
        ),
      gap(10),
      action(Icons.done, tr('تم', 'Done'), () => Navigator.pop(c), main: true),
    ],
  ),
);
Future<void> resize(Doc doc) async {
  double? width = doc.width, height = doc.height;
  await sheet(
    () => tr('قياس البطاقة بالملمتر', 'Size in millimetres'),
    (c) => StatefulBuilder(
      builder: (c, update) {
        final ok =
            width != null &&
            height != null &&
            width! >= 10 &&
            width! <= 132 &&
            height! >= 10 &&
            height! <= 180;
        Future<void> change(double w, double h) async {
          await work(() async {
            await invoke('resize', {'id': doc.id, 'width': w, 'height': h});
            await app.load();
          });
          if (c.mounted) Navigator.pop(c);
        }

        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final w in [true, false])
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: TextFormField(
                  initialValue: (w ? doc.width : doc.height).toString(),
                  keyboardType: const TextInputType.numberWithOptions(
                    decimal: true,
                  ),
                  decoration: InputDecoration(
                    labelText: w
                        ? tr('العرض', 'Width')
                        : tr('الارتفاع', 'Height'),
                  ),
                  onChanged: (s) => update(() {
                    if (w) {
                      width = double.tryParse(s);
                    } else {
                      height = double.tryParse(s);
                    }
                  }),
                ),
              ),
            hint(
              tr(
                'العرض بين 10 و132 مم، والارتفاع بين 10 و180 مم.',
                'Width 10–132 mm, height 10–180 mm.',
              ),
            ),
            TextButton(
              onPressed: () => change(85.6, 53.98),
              child: Text(
                tr('إرجاع القياس الطبيعي', 'Reset to actual card size'),
              ),
            ),
            action(
              Icons.check,
              tr('تطبيق', 'Apply'),
              ok ? () => change(width!, height!) : null,
              main: true,
            ),
          ],
        );
      },
    ),
  );
}

Future<Data?> generate({
  bool archive = false,
  String? password,
  String? title,
}) async {
  final list = app.queue;
  if (list.isEmpty) return null;
  return work(
    () => invoke('pdf', {
      'ids': list.map((d) => d.id).toList(),
      ...printOptions,
      'title': title ?? list.first.name,
      'archive': archive,
      'password': password,
    }).then(asMap),
  );
}

Future<void> output(String type) async {
  if (app.queue.isEmpty) return;
  if (type == 'print' && app.queue.any((d) => d.card && d.pages.length == 1)) {
    if (!await confirm(
      tr('بطاقة بلا وجه خلفي', 'Missing reverse side'),
      tr(
        'إحدى البطاقات المحدّدة لها وجه واحد فقط. هل تريد طباعة الصور المتاحة؟',
        'Some cards only have a front. Print available images?',
      ),
      tr('طباعة', 'Print'),
    ))
      return;
  }
  if (type == 'save') {
    final mode = await sheet<String>(
      () => tr('حفظ PDF', 'Save PDF'),
      (c) => Column(
        children: [
          tile(
            Icons.inventory_2_outlined,
            tr('حفظ في الأرشيف', 'Save in archive'),
            () => Navigator.pop(c, 'archive'),
          ),
          tile(
            Icons.download_outlined,
            tr('الأرشيف وتنزيل نسخة', 'Archive and download'),
            () => Navigator.pop(c, 'download'),
          ),
          tile(
            Icons.password,
            tr('حفظ نسخة محمية بكلمة مرور', 'Save password-protected PDF'),
            () => Navigator.pop(c, 'encrypt'),
          ),
        ],
      ),
    );
    if (mode == null) return;
    final name = await input(
      tr('اسم الملف', 'File name'),
      initial: app.queue.length == 1
          ? app.queue.first.name
          : tr('مستمسكاتي', 'Mustamsakati'),
    );
    if (name == null) return;
    final pw = mode == 'encrypt' ? await newPassword() : null;
    if (mode == 'encrypt' && pw == null) return;
    final result = await generate(archive: true, password: pw, title: name);
    if (result == null) return;
    await app.load();
    notify(tr('حُفظ الملف في الأرشيف.', 'Saved in archive.'));
    if (mode != 'archive') await downloadPdf(result);
    return;
  }
  final pdf = await generate(archive: type == 'print');
  if (pdf == null) return;
  if (type == 'print') {
    await app.load();
    await printNow(pdf);
  } else {
    try {
      await page(Preview(pdf, true));
    } finally {
      await invoke('discard', {'path': pdf['path']});
    }
  }
}

Future<void> downloadPdf(Data pdf) async {
  await work(() async {
    final name = pdf['title'].toString().replaceAll(RegExp(r'[/\\]'), '_');
    if (await invoke('export', {'path': pdf['path'], 'name': '$name.pdf'}) ==
        true)
      notify(tr('تم تنزيل الملف.', 'PDF downloaded.'));
  });
}

Future<void> printNow(Data pdf) async {
  await work(
    () => invoke('print', pdf),
    error: tr(
      'خدمة الطباعة غير متاحة. يمكنك حفظ الملف بصيغة PDF.',
      'Print service unavailable. Save as PDF instead.',
    ),
  );
}

class Preview extends StatefulWidget {
  final Data pdf;
  final bool current;
  const Preview(this.pdf, this.current, {super.key});
  @override
  State<Preview> createState() => _PreviewState();
}

class _PreviewState extends State<Preview> {
  int index = 0;
  Data? rendered;
  bool error = false;
  @override
  void initState() {
    super.initState();
    load(0);
  }

  Future<void> load(int i) async {
    setState(() {
      rendered = null;
      error = false;
      index = i;
    });
    try {
      final data = asMap(
        await invoke('renderPdf', {'index': i, 'path': widget.pdf['path']}),
      );
      if (mounted) setState(() => rendered = data);
    } catch (e) {
      if (mounted) setState(() => error = true);
    }
  }

  @override
  Widget build(BuildContext c) {
    final count = rendered?['count'] ?? widget.pdf['count'] ?? 1;
    return Scaffold(
      appBar: AppBar(
        title: heading(tr('معاينة الطباعة', 'Print preview')),
        actions: [
          IconButton(
            tooltip: tr('الرئيسية', 'Home'),
            onPressed: () => Navigator.popUntil(c, (r) => r.isFirst),
            icon: const Icon(Icons.home_outlined),
          ),
        ],
      ),
      body: Column(
        children: [
          Expanded(
            child: Center(
              child: error
                  ? Text(tr('تعذّر فتح الملف.', 'Unable to open PDF.'))
                  : rendered == null
                  ? const CircularProgressIndicator()
                  : InteractiveViewer(
                      key: ValueKey(index),
                      maxScale: 6,
                      child: Padding(
                        padding: const EdgeInsets.all(12),
                        child: Image.memory(
                          rendered!['image'],
                          fit: BoxFit.contain,
                        ),
                      ),
                    ),
            ),
          ),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              IconButton(
                onPressed: rendered != null && index > 0
                    ? () => load(index - 1)
                    : null,
                icon: const Icon(Icons.chevron_left),
              ),
              Text('${index + 1} / $count'),
              IconButton(
                onPressed: rendered != null && index + 1 < count
                    ? () => load(index + 1)
                    : null,
                icon: const Icon(Icons.chevron_right),
              ),
            ],
          ),
          hint(
            tr(
              'للطباعة بالقياس الطبيعي اختر الحجم الفعلي ١٠٠٪',
              'Print at actual size, 100%',
            ),
          ),
          gap(),
        ],
      ),
      bottomNavigationBar: bar([
        Expanded(
          child: action(
            Icons.save_alt,
            'PDF',
            () => widget.current ? output('save') : downloadPdf(widget.pdf),
          ),
        ),
        gap(10),
        Expanded(
          child: action(
            Icons.print_outlined,
            tr('طباعة', 'Print'),
            rendered == null
                ? null
                : () => widget.current
                      ? output('print')
                      : printNow({
                          ...widget.pdf,
                          'count': count,
                          'landscape': rendered!['landscape'],
                          'format': rendered!['format'],
                        }),
            main: true,
          ),
        ),
      ]),
    );
  }
}

Future<void> libraryView(String kind) async {
  await page(Archive(kind));
}

class Archive extends StatefulWidget {
  final String kind;
  const Archive(this.kind, {super.key});
  @override
  State<Archive> createState() => _ArchiveState();
}

class _ArchiveState extends State<Archive> {
  String search = '';
  bool matches(String title) =>
      title.toLowerCase().contains(search.toLowerCase().trim());
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: app,
    builder: (context, _) {
      final pdf = widget.kind == 'pdf', trash = widget.kind == 'trash';
      final list = app.pdfs.where((m) => matches(m['title'])).toList();
      final items = app.docs
          .where(
            (d) =>
                app.ids(widget.kind).contains(d.id) &&
                (trash || !app.ids('trash').contains(d.id)) &&
                matches(d.name),
          )
          .toList();
      return Scaffold(
        appBar: AppBar(
          title: heading(
            pdf
                ? tr('الأرشيف', 'Archive')
                : trash
                ? tr('سلة المحذوفات', 'Trash')
                : tr('المفضلة', 'Favorites'),
          ),
        ),
        body: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            TextField(
              decoration: InputDecoration(
                prefixIcon: const Icon(Icons.search),
                hintText: tr('بحث بالاسم', 'Search by name'),
                fillColor: app.surface,
              ),
              onChanged: (v) => setState(() => search = v),
            ),
            gap(16),
            if (pdf ? list.isEmpty : items.isEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 84),
                child: Center(
                  child: hint(tr('لا توجد مستندات هنا', 'No documents here')),
                ),
              ),
            if (pdf)
              for (final f in list) ...[
                panel(
                  tile(
                    f['protected']
                        ? Icons.lock_outline
                        : Icons.picture_as_pdf_outlined,
                    f['title'],
                    () => pdfMenu(f),
                    sub: DateTime.fromMillisecondsSinceEpoch(
                      f['date'],
                    ).toString().substring(0, 16),
                    end: const Icon(Icons.more_horiz),
                  ),
                  pad: 8,
                ),
                gap(),
              ]
            else
              for (final d in items) ...[
                if (!trash)
                  documentPanel(d)
                else
                  panel(
                    Column(
                      children: [
                        tile(
                          Icons.description_outlined,
                          d.name,
                          () => app.toggle('trash', d.id),
                          sub: tr('اضغط للاستعادة', 'Tap to restore'),
                          end: const Icon(Icons.restore),
                        ),
                        TextButton.icon(
                          icon: const Icon(Icons.delete_forever_outlined),
                          onPressed: () async {
                            if (await confirm(
                              tr('حذف نهائي؟', 'Delete permanently?'),
                              tr(
                                'سيُحذف المستمسك وصوره الأصلية ولا يمكن التراجع.',
                                'This removes the document and originals permanently.',
                              ),
                              tr('حذف', 'Delete'),
                              danger: true,
                            )) {
                              await work(() async {
                                await invoke('delete', {'id': d.id});
                                for (final key in ['trash', 'fav', 'order']) {
                                  app.options[key] = (app.ids(
                                    key,
                                  )..remove(d.id)).toList();
                                }
                                await app.persist();
                                await app.load();
                              });
                            }
                          },
                          label: Text(
                            tr('حذف نهائي', 'Delete permanently'),
                            style: const TextStyle(color: Colors.redAccent),
                          ),
                        ),
                      ],
                    ),
                  ),
                gap(),
              ],
          ],
        ),
      );
    },
  );
}

Future<void> pdfMenu(Data f) async {
  final option = await sheet<String>(
    () => f['title'],
    (c) => Column(
      children: [
        if (!f['protected'])
          tile(
            Icons.visibility_outlined,
            tr('معاينة PDF', 'Preview PDF'),
            () => Navigator.pop(c, 'preview'),
          )
        else
          hint(
            tr(
              'نزّل الملف المحمي لفتحه بكلمة المرور في قارئ PDF.',
              'Download to open this protected file in a PDF reader.',
            ),
          ),
        tile(
          Icons.download,
          tr('تنزيل', 'Download'),
          () => Navigator.pop(c, 'download'),
        ),
        tile(
          Icons.edit_outlined,
          tr('تعديل الاسم', 'Rename'),
          () => Navigator.pop(c, 'rename'),
        ),
        tile(
          Icons.delete_outline,
          tr('حذف الملف', 'Delete PDF'),
          () => Navigator.pop(c, 'delete'),
          danger: true,
        ),
      ],
    ),
  );
  if (option == 'preview') await page(Preview(f, false));
  if (option == 'download') await downloadPdf(f);
  if (option == 'rename') {
    final title = await input(
      tr('اسم الملف', 'File name'),
      initial: f['title'],
    );
    if (title != null)
      await work(() async {
        await invoke('renamePdf', {'path': f['path'], 'title': title});
        await app.load();
      });
  }
  if (option == 'delete' &&
      await confirm(
        tr('حذف الملف المحفوظ؟', 'Delete saved PDF?'),
        tr('لن تتأثر المستمسكات الأصلية.', 'Your original scans are kept.'),
        tr('حذف', 'Delete'),
        danger: true,
      )) {
    await work(() async {
      await invoke('deletePdf', {'path': f['path']});
      await app.load();
    });
  }
}
