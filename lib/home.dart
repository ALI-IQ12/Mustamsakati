part of 'main.dart';

Widget glyph(String id, {Color? color, double size = 21}) => Image.asset(
  'assets/studio/$id.png',
  width: size,
  height: size,
  color: color ?? app.ink,
  excludeFromSemantics: true,
  filterQuality: FilterQuality.high,
);
void tapFeedback() {
  if (app.options['buzz'] == true) HapticFeedback.selectionClick();
}

Widget fitLabel(
  String text, {
  double size = 14,
  Color? color,
  bool bold = true,
}) => FittedBox(
  fit: BoxFit.scaleDown,
  child: Text(
    text,
    maxLines: 1,
    style: TextStyle(
      color: color,
      fontSize: size,
      fontWeight: bold ? FontWeight.w700 : FontWeight.normal,
    ),
  ),
);
BoxDecoration studioPanel({bool marked = false}) => BoxDecoration(
  color: app.surface,
  borderRadius: BorderRadius.circular(app.radius),
  border: Border.all(color: app.line),
  boxShadow: app.dark
      ? null
      : const [
          BoxShadow(
            blurRadius: 10,
            offset: Offset(0, 3),
            color: Color(0x10152e44),
          ),
        ],
);

class Home extends StatelessWidget {
  const Home({super.key});
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: app,
    builder: (context, _) {
      if (!app.ready)
        return Scaffold(
          body: Center(
            child: app.failed
                ? FilledButton(
                    onPressed: app.init,
                    child: Text(tr('إعادة المحاولة', 'Retry')),
                  )
                : const CircularProgressIndicator(),
          ),
        );
      final docs = app.active,
          all = docs.isNotEmpty && app.queue.length == docs.length;
      final narrow = MediaQuery.sizeOf(context).width < 350;
      return PopScope(
        canPop: !app.busy,
        child: Scaffold(
          drawer: appDrawer(),
          appBar: AppBar(
            toolbarHeight: narrow ? 62 : 72,
            leadingWidth: 49,
            leading: Builder(
              builder: (c) => IconButton(
                tooltip: tr('القائمة', 'Menu'),
                onPressed: () => Scaffold.of(c).openDrawer(),
                icon: glyph('menu', size: 25),
              ),
            ),
            titleSpacing: 0,
            title: Row(
              children: [
                logo(app.icon, narrow ? 26 : 33),
                gap(8),
                Flexible(
                  child: fitLabel(tr('مستمسكاتي', 'Mustamsakati'), size: 22),
                ),
              ],
            ),
            actions: [
              OutlinedButton(
                onPressed: designPicker,
                style: OutlinedButton.styleFrom(
                  backgroundColor: app.surface,
                  side: BorderSide(color: app.line),
                  minimumSize: const Size(0, 36),
                  padding: EdgeInsets.symmetric(horizontal: narrow ? 6 : 11),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (!narrow) ...[
                      glyph('swatch-book', color: app.color, size: 17),
                      gap(6),
                    ],
                    fitLabel(
                      tr('التصميم', 'Design'),
                      size: 13,
                      color: app.color,
                    ),
                  ],
                ),
              ),
              IconButton(
                tooltip: tr('الأرشيف', 'Archive'),
                onPressed: () => libraryView('docs'),
                icon: glyph('archive'),
              ),
              gap(5),
            ],
          ),
          body: ListView(
            padding: EdgeInsets.fromLTRB(
              narrow ? 11 : 16,
              16,
              narrow ? 11 : 16,
              21,
            ),
            children: [
              RepaintBoundary(
                child: ScanHero(
                  key: ValueKey((app.design, app.accent, app.english)),
                ),
              ),
              gap(14),
              shortcuts(docs.length),
              if (app.options['draft'] != null) ...[
                gap(),
                action(
                  Icons.history,
                  tr('استكمال التعديل الأخير', 'Resume draft'),
                  recoverDraft,
                ),
              ],
              if (docs.isNotEmpty) ...[
                gap(12),
                Row(
                  children: [
                    Flexible(
                      child: heading(
                        tr('قائمة الطباعة', 'Print queue'),
                        size: 19,
                      ),
                    ),
                    gap(7),
                    tag('${docs.length}', app.color),
                    const Spacer(),
                    TextButton(
                      style: TextButton.styleFrom(
                        minimumSize: const Size(0, 40),
                        padding: const EdgeInsets.symmetric(horizontal: 4),
                      ),
                      onPressed: () {
                        if (all) {
                          app.selected.clear();
                        } else {
                          app.selected.addAll(docs.map((d) => d.id));
                        }
                        app.persist();
                      },
                      child: fitLabel(
                        all
                            ? tr('إلغاء التحديد', 'Deselect all')
                            : tr('تحديد الكل', 'Select all'),
                        size: 13,
                        color: app.color,
                      ),
                    ),
                  ],
                ),
                gap(6),
                for (final d in docs) ...[documentPanel(d), gap(13)],
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: CustomPaint(
                    painter: DashBorder(app.sub.withValues(alpha: .5)),
                    child: TextButton.icon(
                      onPressed: () => beginScan('choose'),
                      icon: const Icon(Icons.add),
                      label: Text(tr('إضافة مستمسك', 'Add document')),
                    ),
                  ),
                ),
                if (docs.any((d) => app.ids('demo').contains(d.id)))
                  TextButton.icon(
                    onPressed: removeSamples,
                    icon: const Icon(Icons.delete_outline, size: 18),
                    label: Text(
                      tr('إزالة النماذج التجريبية', 'Remove samples'),
                    ),
                  ),
                TextButton.icon(
                  onPressed: clearDocs,
                  icon: Icon(Icons.delete_sweep_outlined, color: app.sub),
                  label: hint(tr('مسح جميع المستندات', 'Clear all documents')),
                ),
              ] else ...[
                gap(46),
                Center(
                  child: Icon(
                    Icons.document_scanner_outlined,
                    size: 55,
                    color: app.color,
                  ),
                ),
                gap(),
                Center(
                  child: heading(
                    tr('ابدأ بمستمسكك الأول', 'Start your first scan'),
                  ),
                ),
                gap(8),
                Text(
                  tr(
                    'صوّر المستمسك أو اختر صورة من المعرض.',
                    'Capture a document or choose a photo.',
                  ),
                  textAlign: TextAlign.center,
                  style: TextStyle(color: app.sub),
                ),
                gap(16),
                Center(
                  child: action(
                    Icons.image_outlined,
                    tr('تجربة النماذج', 'Try samples'),
                    loadSamples,
                  ),
                ),
              ],
              gap(7),
              TextButton.icon(
                onPressed: aboutStudio,
                icon: Icon(Icons.info_outline, size: 16, color: app.sub),
                label: hint(tr('مستمسكاتي 4.0', 'Mustamsakati 4.0')),
              ),
            ],
          ),
          bottomNavigationBar: docs.isEmpty
              ? null
              : Container(
                  decoration: BoxDecoration(
                    color: app.surface,
                    border: Border(top: BorderSide(color: app.line)),
                  ),
                  child: SafeArea(
                    top: false,
                    minimum: const EdgeInsets.fromLTRB(16, 12, 16, 12),
                    child: Row(
                      children: [
                        Expanded(
                          flex: 11,
                          child: foot(
                            'preview',
                            tr('معاينة', 'Preview'),
                            'eye',
                          ),
                        ),
                        gap(9),
                        Expanded(
                          flex: 13,
                          child: foot('print', tr('طباعة', 'Print'), 'printer'),
                        ),
                        gap(9),
                        SizedBox(
                          width: 51,
                          child: foot('save', '', 'file-down'),
                        ),
                      ],
                    ),
                  ),
                ),
        ),
      );
    },
  );
  Widget foot(String id, String text, String ico) {
    final main = id == 'print',
        fg = main ? (app.dark ? Colors.black : Colors.white) : app.ink;
    final button = FilledButton(
      onPressed: app.queue.isEmpty ? null : () => output(id),
      style: FilledButton.styleFrom(
        minimumSize: const Size(0, 52),
        padding: const EdgeInsets.symmetric(horizontal: 6),
        backgroundColor: main ? app.color : app.fill,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(app.design == 2 ? 32 : 15),
        ),
        side: main ? null : BorderSide(color: app.line),
      ),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            glyph(ico, color: fg),
            if (text.isNotEmpty) ...[
              gap(8),
              fitLabel(text, color: fg, size: 16),
            ],
          ],
        ),
      ),
    );
    return text.isEmpty
        ? Tooltip(message: tr('حفظ PDF', 'Save PDF'), child: button)
        : button;
  }
}

Future<void> clearDocs() async {
  if (await confirm(
    tr('مسح جميع المستندات؟', 'Clear all documents?'),
    tr(
      'تُنقل المستمسكات إلى سلة المحذوفات. تبقى ملفات PDF المحفوظة في الأرشيف.',
      'Documents move to Trash. Saved PDFs stay in the archive.',
    ),
    tr('نقل إلى السلة', 'Move to trash'),
    danger: true,
  )) {
    app.selected.clear();
    app.set('trash', app.docs.map((d) => d.id).toList());
  }
}

Widget tag(String label, Color color, {String? symbol}) => Container(
  padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 3),
  decoration: BoxDecoration(
    color: Color.alphaBlend(color.withValues(alpha: .08), app.surface),
    borderRadius: BorderRadius.circular(8),
  ),
  child: Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      if (symbol != null) ...[glyph(symbol, color: color, size: 15), gap(3)],
      fitLabel(label, size: 12, color: color),
    ],
  ),
);
Widget shortcuts(int n) {
  final pro = app.design == 1, lux = app.design == 2;
  final tools = <(String, String, VoidCallback)>[
    ('layers-2', tr('عدة بطاقات', 'Batch'), batchMenu),
    (
      'arrow-up-down',
      tr('الترتيب', 'Order'),
      n < 2
          ? () => notify(
              tr('أضف مستمسكين لترتيبهما', 'Add two documents to sort'),
            )
          : sortDocs,
    ),
    (
      'zap',
      app.quick ? tr('سريع مفعّل', 'Quick on') : tr('مسح سريع', 'Quick scan'),
      () {
        tapFeedback();
        app.set('quick', !app.quick);
        notify(
          app.quick
              ? tr(
                  'اختر الكاميرا أو المعرض. ستظهر مراجعة سريعة عند وضوح الحواف.',
                  'Choose a source to start Quick scan.',
                )
              : tr('عُدت إلى المراجعة الكاملة', 'Full review on'),
        );
      },
    ),
    ('sliders-horizontal', tr('إعداد الورق', 'Paper'), paperSettings),
  ];
  Widget tool(int i) {
    final (icon, title, call) = tools[i];
    final on = app.quick && icon == 'zap';
    final pic = glyph(icon, size: 22, color: app.color);
    return InkWell(
      onTap: call,
      borderRadius: BorderRadius.circular(13),
      child: Container(
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: on
              ? app.tint
              : pro
              ? app.surface
              : null,
          border: pro ? Border.all(color: app.line) : null,
          borderRadius: BorderRadius.circular(10),
        ),
        padding: const EdgeInsets.symmetric(horizontal: 3),
        height: pro
            ? 43
            : lux
            ? 75
            : 54,
        child: pro
            ? Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  pic,
                  gap(8),
                  Flexible(child: fitLabel(title, size: 13)),
                ],
              )
            : Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  if (lux)
                    Container(
                      padding: const EdgeInsets.all(12),
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: app.surface,
                        border: Border.all(color: app.line),
                      ),
                      child: pic,
                    )
                  else
                    pic,
                  gap(6),
                  SizedBox(
                    height: 19,
                    child: fitLabel(
                      title,
                      size: 13,
                      color: on ? app.color : null,
                    ),
                  ),
                ],
              ),
      ),
    );
  }

  if (pro)
    return Column(
      children: [
        for (int i = 0; i < tools.length; i += 2) ...[
          if (i > 0) gap(7),
          Row(
            children: [
              Expanded(child: tool(i)),
              if (i + 1 < tools.length) ...[
                gap(7),
                Expanded(child: tool(i + 1)),
              ],
            ],
          ),
        ],
      ],
    );
  return Container(
    decoration: lux ? null : studioPanel(),
    padding: EdgeInsets.symmetric(horizontal: 2, vertical: lux ? 0 : 10),
    child: Row(
      children: [
        for (int i = 0; i < tools.length; i++) ...[
          if (i > 0 && !lux) Container(height: 32, width: 1, color: app.line),
          Expanded(child: tool(i)),
        ],
      ],
    ),
  );
}

class ScanHero extends StatelessWidget {
  const ScanHero({super.key});
  @override
  Widget build(BuildContext context) {
    final pro = app.design == 1, lux = app.design == 2;
    final deep = Color(
      const [
        0xff102755,
        0xff421f67,
        0xff005049,
        0xff892d40,
        0xff201928,
        0xff812a52,
        0xff0a4e61,
        0xff2c3948,
      ][app.accent],
    );
    final mid = Color.lerp(deep, Color(darkColors[app.accent]), .39)!;
    final colors = lux && app.accent == 4
        ? const [Color(0xff946c3a), Color(0xff4d3c56), Color(0xff211a2d)]
        : pro && app.accent == 0
        ? const [Color(0xff13234a), Color(0xff254d9c)]
        : app.accent == 2
        ? const [Color(0xff12aa94), Color(0xff007968), Color(0xff005049)]
        : [mid, deep];
    Widget source(bool camera) => FilledButton(
      style: FilledButton.styleFrom(
        backgroundColor: camera
            ? (lux ? const Color(0xffffdc9f) : Colors.white)
            : Colors.white.withValues(alpha: .11),
        side: camera ? null : const BorderSide(color: Colors.white38),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(pro ? 8 : 13),
        ),
        minimumSize: const Size(0, 44),
        padding: const EdgeInsets.symmetric(horizontal: 8),
      ),
      onPressed: () => beginScan(camera ? 'camera' : 'gallery'),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: Row(
          children: [
            glyph(
              camera ? 'camera' : 'images',
              size: 19,
              color: camera ? deep : Colors.white,
            ),
            gap(6),
            fitLabel(
              camera ? tr('الكاميرا', 'Camera') : tr('المعرض', 'Gallery'),
              color: camera ? deep : Colors.white,
            ),
          ],
        ),
      ),
    );
    return Container(
      height: lux
          ? 166
          : pro
          ? 152
          : 160,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(app.radius),
        boxShadow: const [
          BoxShadow(
            color: Color(0x1a0b302b),
            blurRadius: 14,
            offset: Offset(0, 5),
          ),
        ],
        gradient: LinearGradient(
          begin: Alignment.bottomLeft,
          end: Alignment.topRight,
          colors: colors,
        ),
      ),
      clipBehavior: Clip.antiAlias,
      child: CustomPaint(
        painter: pro ? const HeroPattern() : null,
        child: LayoutBuilder(
          builder: (context, size) {
            final w = size.maxWidth;
            return Stack(
              children: [
                if (!pro)
                  Positioned.fill(
                    child: Image.asset(
                      'assets/studio/pattern${app.design}.png',
                      fit: BoxFit.fill,
                      excludeFromSemantics: true,
                    ),
                  ),
                PositionedDirectional(
                  end: pro ? w * .06 : w * .016,
                  top: pro ? 1 : 10,
                  width: w * (pro ? 0.32 : .41),
                  height: pro ? 87 : size.maxHeight - 20,
                  child: Image.asset(
                    'assets/studio/card${app.accent}.webp',
                    excludeFromSemantics: true,
                    filterQuality: FilterQuality.high,
                  ),
                ),
                PositionedDirectional(
                  top: pro ? 14 : 21,
                  start: 17,
                  width: w * .53,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      SizedBox(
                        height: 34,
                        child: fitLabel(
                          tr('مسح مستمسك', 'Scan document'),
                          size: 25,
                          color: lux ? const Color(0xffffe3b6) : Colors.white,
                        ),
                      ),
                      gap(4),
                      FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Row(
                          children: [
                            glyph(
                              'shield-check',
                              size: 16,
                              color: Colors.white,
                            ),
                            gap(5),
                            fitLabel(
                              tr(
                                'معالجة آمنة على هاتفك',
                                'Processed on your phone',
                              ),
                              size: 13,
                              color: Colors.white,
                              bold: false,
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                PositionedDirectional(
                  bottom: pro ? 14 : 20,
                  start: 17,
                  end: pro ? 17 : w * .44,
                  child: Row(
                    children: [
                      Expanded(child: source(true)),
                      gap(8),
                      Expanded(child: source(false)),
                    ],
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}

class HeroPattern extends CustomPainter {
  const HeroPattern();
  @override
  void paint(Canvas c, Size s) {
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = .7
      ..color = Colors.white.withValues(alpha: .069);
    for (double x = 0; x < s.width; x += 15)
      c.drawLine(Offset(x, 0), Offset(x, s.height), paint);
    for (double y = 0; y < s.height; y += 15)
      c.drawLine(Offset(0, y), Offset(s.width, y), paint);
  }

  @override
  bool shouldRepaint(HeroPattern old) => false;
}

class DashBorder extends CustomPainter {
  final Color color;
  DashBorder(this.color);
  @override
  void paint(Canvas canvas, Size s) {
    final p = Path()
      ..addRRect(
        RRect.fromRectAndRadius(
          (Offset.zero & s).deflate(1),
          const Radius.circular(12),
        ),
      );
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1;
    for (final edge in p.computeMetrics()) {
      for (double k = 0; k < edge.length; k += 8) {
        canvas.drawPath(edge.extractPath(k, k + 4), paint);
      }
    }
  }

  @override
  bool shouldRepaint(DashBorder old) => color != old.color;
}

Future<void> sortDocs() async {
  final order = app.active.toList();
  await sheet(
    () => tr('ترتيب الطباعة', 'Print order'),
    (ctx) => StatefulBuilder(
      builder: (ctx, update) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          hint(
            tr(
              'اسحب البطاقات لتغيير ترتيبها. أول بطاقة تظهر أعلى الورقة.',
              'Drag the cards into order. The first card prints at the top.',
            ),
          ),
          ReorderableListView.builder(
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            buildDefaultDragHandles: false,
            itemCount: order.length,
            onReorder: (old, next) {
              update(() {
                if (next > old) next--;
                order.insert(next, order.removeAt(old));
              });
            },
            itemBuilder: (context, i) => ListTile(
              key: ValueKey(order[i].id),
              leading: thumbnail(order[i], width: 46),
              contentPadding: EdgeInsets.zero,
              title: Text(
                order[i].name,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
              ),
              subtitle: Row(
                children: [
                  for (final diff in [-1, 1])
                    IconButton(
                      tooltip: diff < 0
                          ? tr('تحريك للأعلى', 'Move up')
                          : tr('تحريك للأسفل', 'Move down'),
                      icon: Icon(
                        diff < 0 ? Icons.arrow_upward : Icons.arrow_downward,
                        size: 20,
                      ),
                      onPressed: i + diff < 0 || i + diff >= order.length
                          ? null
                          : () => update(
                              () => order.insert(i + diff, order.removeAt(i)),
                            ),
                    ),
                ],
              ),
              trailing: ReorderableDragStartListener(
                index: i,
                child: const Padding(
                  padding: EdgeInsets.all(12),
                  child: Icon(Icons.drag_handle),
                ),
              ),
            ),
          ),
          action(Icons.check, tr('حفظ الترتيب', 'Save order'), () {
            app.docs = [
              ...order,
              ...app.docs.where((d) => app.ids('trash').contains(d.id)),
            ];
            app.set('order', app.docs.map((d) => d.id).toList());
            Navigator.pop(ctx);
          }, main: true),
        ],
      ),
    ),
  );
}

Future<void> docMenu(Doc d) async {
  final fav = app.ids('fav').contains(d.id);
  final choice = await sheet<String>(
    () => d.name,
    (c) => Column(
      children: [
        if (d.card && d.pages.length <= 2) ...[
          for (int i = 0; i < d.pages.length; i++)
            tile(
              Icons.crop_rounded,
              tr('تعديل ${d.face(i)}', 'Edit ${d.face(i)}'),
              () => Navigator.pop(c, 'face$i'),
            ),
          if (d.pages.length == 2)
            tile(
              Icons.swap_horiz,
              tr('تبديل الوجهين', 'Swap sides'),
              () => Navigator.pop(c, 'swap'),
            ),
        ] else
          tile(
            Icons.crop_rounded,
            tr('تعديل القص والمعالجة', 'Edit crop and processing'),
            () => Navigator.pop(c, 'edit'),
          ),
        tile(
          Icons.copy_all_outlined,
          tr('عدد النسخ', 'Copies'),
          () => Navigator.pop(c, 'copies'),
          end: Text('${copies(d)}'),
        ),
        tile(
          Icons.add_a_photo_outlined,
          tr('إضافة وجه أو صفحة', 'Add side or page'),
          () => Navigator.pop(c, 'add'),
        ),
        tile(
          Icons.restart_alt,
          tr('استبدال الصورة', 'Replace image'),
          () => Navigator.pop(c, 'replace'),
        ),
        tile(
          Icons.edit_outlined,
          tr('الاسم والنوع والمجلد', 'Document details'),
          () => Navigator.pop(c, 'rename'),
        ),
        if (d.card)
          tile(
            Icons.straighten,
            tr('قياس البطاقة', 'Card size'),
            () => Navigator.pop(c, 'size'),
            sub: '${d.width} × ${d.height} ${tr('مم', 'mm')}',
          ),
        tile(
          fav ? Icons.star : Icons.star_outline,
          fav
              ? tr('إزالة من المفضلة', 'Remove favorite')
              : tr('إضافة للمفضلة', 'Favorite'),
          () => Navigator.pop(c, 'fav'),
        ),
        tile(
          Icons.delete_outline,
          tr('نقل إلى سلة المحذوفات', 'Move to trash'),
          () => Navigator.pop(c, 'trash'),
          danger: true,
        ),
      ],
    ),
  );
  if (choice == 'copies') {
    await countCopies(d);
  } else if (choice == 'swap') {
    await work(() async {
      await invoke('swap', {'id': d.id});
      await app.load();
    });
  } else if (choice == 'face0' || choice == 'face1') {
    await editDoc(d, choice == 'face0' ? 0 : 1);
  } else if (choice == 'edit' || choice == 'replace') {
    final i = d.pages.length == 1
        ? 0
        : await sheet<int>(
            () => d.name,
            (c) => Column(
              children: [
                for (int i = 0; i < d.pages.length; i++)
                  tile(
                    Icons.image_outlined,
                    d.face(i),
                    () => Navigator.pop(c, i),
                  ),
              ],
            ),
          );
    if (i != null) {
      if (choice == 'edit') {
        await editDoc(d, i);
      } else {
        await addFace(d, index: i);
      }
    }
  } else if (choice == 'add') {
    await addFace(d);
  } else if (choice == 'rename') {
    await details(d);
  } else if (choice == 'size') {
    await resize(d);
  } else if (choice == 'fav') {
    app.toggle('fav', d.id);
  } else if (choice == 'trash' &&
      await confirm(
        d.name,
        tr(
          'تقدر تسترجع المستمسك من سلة المحذوفات.',
          'You can restore this document from Trash.',
        ),
        tr('نقل إلى السلة', 'Move to trash'),
        danger: true,
      )) {
    app.toggle('trash', d.id);
  }
}
