part of 'main.dart';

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
                    child: Text(tr('إعادة المحاولة', 'Try again')),
                  )
                : const CircularProgressIndicator(),
          ),
        );
      final docs = app.active;
      final all = docs.isNotEmpty && app.queue.length == docs.length;
      return PopScope(
        canPop: !app.busy,
        child: Scaffold(
          drawer: appDrawer(),
          appBar: AppBar(
            leading: Builder(
              builder: (c) => IconButton(
                tooltip: tr('القائمة', 'Menu'),
                onPressed: () => Scaffold.of(c).openDrawer(),
                icon: const Icon(Icons.menu_rounded),
              ),
            ),
            titleSpacing: 0,
            title: Row(
              children: [
                logo(app.icon, 32),
                gap(9),
                Expanded(
                  child: Text(
                    tr('مستمسكاتي', 'Mustamsakati'),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
            actions: [
              IconButton(
                tooltip: tr('المظهر', 'Theme'),
                onPressed: () {
                  app.dark = !app.dark;
                  app.persist();
                },
                icon: Icon(
                  app.dark
                      ? Icons.light_mode_outlined
                      : Icons.dark_mode_outlined,
                ),
              ),
              IconButton(
                tooltip: tr('الأرشيف', 'Archive'),
                onPressed: () => libraryView('docs'),
                icon: const Icon(Icons.inventory_2_outlined),
              ),
              gap(4),
            ],
          ),
          body: ListView(
            padding: const EdgeInsets.fromLTRB(16, 14, 16, 24),
            children: [
              const ScanHero(),
              gap(),
              Row(
                children: [
                  smallTool(
                    Icons.layers_outlined,
                    tr('عدة بطاقات', 'Batch'),
                    batchMenu,
                  ),
                  gap(7),
                  smallTool(
                    Icons.swap_vert_rounded,
                    tr('الترتيب', 'Order'),
                    docs.length < 2 ? null : sortDocs,
                  ),
                  gap(7),
                  smallTool(
                    Icons.tune,
                    tr('إعداد الورق', 'Layout'),
                    paperSettings,
                  ),
                ],
              ),
              gap(16),
              Row(
                children: [
                  Expanded(child: heading(tr('قائمة الطباعة', 'Print queue'))),
                  if (docs.isNotEmpty)
                    TextButton(
                      onPressed: () {
                        if (all) {
                          app.selected.clear();
                        } else {
                          app.selected.addAll(docs.map((d) => d.id));
                        }
                        app.refresh();
                      },
                      child: Text(
                        all
                            ? tr('إلغاء التحديد', 'Deselect all')
                            : tr('تحديد الكل', 'Select all'),
                      ),
                    ),
                ],
              ),
              gap(8),
              if (docs.isEmpty)
                Padding(
                  padding: const EdgeInsets.symmetric(
                    vertical: 51,
                    horizontal: 15,
                  ),
                  child: Column(
                    children: [
                      Icon(Icons.crop_free, size: 54, color: app.color),
                      gap(),
                      heading(
                        tr('ابدأ بمستمسكك الأول', 'Start your first scan'),
                        size: 18,
                      ),
                      gap(6),
                      Text(
                        tr(
                          'صوّر البطاقة أو اخترها من المعرض، ثم راجع الحواف واحفظها.',
                          'Capture or choose a photo, check the edges and save.',
                        ),
                        style: TextStyle(color: app.sub, height: 1.6),
                        textAlign: TextAlign.center,
                      ),
                      gap(18),
                      action(
                        Icons.image_outlined,
                        tr('تجربة النماذج', 'Try samples'),
                        loadSamples,
                      ),
                    ],
                  ),
                ),
              for (final d in docs) ...[documentPanel(d), gap()],
              if (docs.any((d) => app.ids('demo').contains(d.id)))
                TextButton(
                  onPressed: removeSamples,
                  child: Text(tr('إزالة النماذج التجريبية', 'Remove samples')),
                ),
              if (docs.isNotEmpty) ...[
                action(
                  Icons.add,
                  tr('إضافة مستمسك', 'Add document'),
                  () => beginScan('choose'),
                ),
                gap(),
                TextButton.icon(
                  onPressed: () async {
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
                  },
                  icon: const Icon(Icons.delete_sweep_outlined),
                  label: Text(tr('مسح جميع المستندات', 'Clear all documents')),
                ),
              ],
            ],
          ),
          bottomNavigationBar: docs.isEmpty
              ? null
              : bar([
                  Expanded(
                    flex: 10,
                    child: action(
                      Icons.visibility_outlined,
                      tr('معاينة', 'Preview'),
                      app.queue.isEmpty ? null : () => output('preview'),
                    ),
                  ),
                  gap(8),
                  Expanded(
                    flex: 11,
                    child: action(
                      Icons.print_outlined,
                      tr('طباعة', 'Print'),
                      app.queue.isEmpty ? null : () => output('print'),
                      main: true,
                    ),
                  ),
                  gap(8),
                  IconButton.filledTonal(
                    tooltip: tr('حفظ PDF', 'Save PDF'),
                    style: IconButton.styleFrom(
                      backgroundColor: app.fill,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(14),
                      ),
                      minimumSize: const Size(48, 50),
                    ),
                    onPressed: app.queue.isEmpty ? null : () => output('save'),
                    icon: const Icon(Icons.download_for_offline_outlined),
                  ),
                ]),
        ),
      );
    },
  );
}

Widget smallTool(IconData icon, String text, VoidCallback? fn) => Expanded(
  child: Material(
    color: app.surface,
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(14),
      side: BorderSide(color: app.line),
    ),
    clipBehavior: Clip.antiAlias,
    child: InkWell(
      onTap: fn,
      child: SizedBox(
        height: 47,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 7),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: Row(
              children: [
                Icon(icon, color: fn == null ? app.sub : app.color, size: 18),
                gap(6),
                Text(
                  text,
                  style: TextStyle(
                    fontWeight: FontWeight.w600,
                    fontSize: 13,
                    color: fn == null ? app.sub : null,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  ),
);

class ScanHero extends StatelessWidget {
  const ScanHero({super.key});
  @override
  Widget build(BuildContext context) {
    final tint = Color(darkColors[app.accent]);
    final ink = Color.lerp(Color(lightColors[app.accent]), Colors.black, .68)!;
    return Container(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topRight,
          end: Alignment.bottomLeft,
          colors: [Color.lerp(tint, Colors.white, .56)!, tint],
        ),
        borderRadius: BorderRadius.circular(24),
      ),
      padding: const EdgeInsetsDirectional.fromSTEB(16, 20, 8, 20),
      child: Row(
        children: [
          Expanded(
            flex: 7,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  tr('مسح مستمسك', 'Scan document'),
                  style: TextStyle(
                    fontWeight: FontWeight.w700,
                    fontSize: 22,
                    color: ink,
                  ),
                ),
                gap(14),
                FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Row(
                    children: [
                      for (final camera in [true, false]) ...[
                        FilledButton.icon(
                          style: FilledButton.styleFrom(
                            backgroundColor: camera ? ink : Colors.white54,
                            foregroundColor: camera ? Colors.white : ink,
                            minimumSize: const Size(90, 46),
                            padding: const EdgeInsets.symmetric(horizontal: 13),
                          ),
                          icon: Icon(
                            camera
                                ? Icons.photo_camera_outlined
                                : Icons.photo_library_outlined,
                            size: 19,
                          ),
                          onPressed: () =>
                              beginScan(camera ? 'camera' : 'gallery'),
                          label: Text(
                            camera
                                ? tr('الكاميرا', 'Camera')
                                : tr('المعرض', 'Gallery'),
                          ),
                        ),
                        if (camera) gap(7),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ),
          gap(6),
          Expanded(
            flex: 3,
            child: Transform.rotate(
              angle: -.09,
              child: AspectRatio(
                aspectRatio: 1,
                child: CustomPaint(
                  painter: CardArt(Color(lightColors[app.accent]), tint),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class CardArt extends CustomPainter {
  final Color color, tint;
  CardArt(this.color, this.tint);
  @override
  void paint(Canvas canvas, Size s) {
    canvas.scale(s.width / 116);
    final p = Paint()..isAntiAlias = true;
    final round = const Radius.circular(8);
    canvas.save();
    canvas.translate(15, 5);
    canvas.rotate(.21);
    canvas.drawRRect(
      RRect.fromRectAndRadius(const Rect.fromLTWH(0, 0, 94, 62), round),
      p..color = color.withValues(alpha: .78),
    );
    canvas.drawRRect(
      RRect.fromRectAndRadius(const Rect.fromLTWH(9, 9, 36, 3), round),
      p..color = Colors.white30,
    );
    canvas.restore();
    canvas.save();
    canvas.translate(1, 40);
    canvas.rotate(-.07);
    final card = RRect.fromRectAndRadius(
      const Rect.fromLTWH(0, 0, 104, 65),
      round,
    );
    canvas.drawShadow(Path()..addRRect(card), color, 6, false);
    canvas.drawRRect(
      card,
      p
        ..color = Colors.white
        ..shader = LinearGradient(
          colors: [Color.lerp(tint, Colors.white, .67)!, tint],
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
        ).createShader(card.outerRect),
    );
    p
      ..shader = null
      ..color = color;
    canvas.drawCircle(const Offset(21, 25), 8, p);
    canvas.drawRRect(
      RRect.fromRectAndCorners(
        const Rect.fromLTWH(8, 34, 26, 13),
        topLeft: round,
        topRight: round,
      ),
      p,
    );
    for (var i = 0; i < 3; i++)
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(43, 19 + i * 10, 49 - i * 8, 4),
          round,
        ),
        p..color = color.withValues(alpha: .68 - i * .13),
      );
    canvas.restore();
    canvas.drawLine(
      const Offset(1, 64),
      const Offset(114, 64),
      Paint()
        ..color = Colors.white
        ..strokeWidth = 1.6
        ..strokeCap = StrokeCap.round,
    );
  }

  @override
  bool shouldRepaint(CardArt old) => old.color != color;
}

Widget documentPanel(Doc d) {
  final checked = app.selected.contains(d.id);
  void toggle() {
    if (!app.selected.remove(d.id)) app.selected.add(d.id);
    app.refresh();
  }

  final count = math.max(d.pages.length, d.card ? 2 : 1);
  return panel(
    Column(
      children: [
        Row(
          children: [
            InkWell(
              onTap: toggle,
              child: AnimatedContainer(
                duration: const Duration(milliseconds: 150),
                height: 23,
                width: 23,
                decoration: BoxDecoration(
                  color: checked ? app.color : Colors.transparent,
                  border: Border.all(color: checked ? app.color : app.sub),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: checked
                    ? Icon(
                        Icons.check_rounded,
                        size: 18,
                        color: app.dark ? Colors.black : Colors.white,
                      )
                    : null,
              ),
            ),
            gap(10),
            Expanded(
              child: InkWell(
                onTap: () => editDoc(d, 0),
                child: heading(d.name, size: 16),
              ),
            ),
            if (app.ids('demo').contains(d.id)) hint(tr('نموذج', 'Demo')),
            if (copies(d) > 1) hint('×${copies(d)}'),
            if (app.ids('fav').contains(d.id))
              Icon(Icons.star_rounded, size: 20, color: app.color),
            IconButton(
              tooltip: tr('خيارات المستمسك', 'Document options'),
              onPressed: () => docMenu(d),
              icon: const Icon(Icons.more_horiz),
            ),
          ],
        ),
        gap(5),
        for (int i = 0; i < count; i += 2) ...[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (int n = i; n < math.min(count, i + 2); n++) ...[
                if (n != i) gap(12),
                Expanded(
                  child: InkWell(
                    onTap: () =>
                        n < d.pages.length ? editDoc(d, n) : addFace(d),
                    child: Column(
                      children: [
                        AspectRatio(
                          aspectRatio: d.card ? 85.6 / 53.98 : 1.75,
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(12),
                            child: n < d.pages.length
                                ? ColoredBox(
                                    color: app.fill,
                                    child: Image.file(
                                      File(d.pages[n]),
                                      fit: d.card
                                          ? BoxFit.cover
                                          : BoxFit.contain,
                                      cacheWidth: 680,
                                      errorBuilder: (_, _, _) => const Icon(
                                        Icons.broken_image_outlined,
                                      ),
                                    ),
                                  )
                                : CustomPaint(
                                    painter: DashBorder(app.sub),
                                    child: ColoredBox(
                                      color: app.fill.withValues(alpha: .55),
                                      child: FittedBox(
                                        fit: BoxFit.scaleDown,
                                        child: Column(
                                          children: [
                                            Icon(
                                              Icons
                                                  .add_photo_alternate_outlined,
                                              color: app.color,
                                            ),
                                            gap(4),
                                            hint(tr('إضافة صورة', 'Add photo')),
                                          ],
                                        ),
                                      ),
                                    ),
                                  ),
                          ),
                        ),
                        gap(6),
                        Row(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            if (n < d.pages.length)
                              Icon(
                                Icons.edit_square,
                                color: app.color,
                                size: 14,
                              ),
                            gap(4),
                            Flexible(child: hint(d.face(n))),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ),
          gap(6),
        ],
      ],
    ),
    pad: 12,
  );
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
