part of 'main.dart';

Widget appDrawer() => Drawer(
  backgroundColor: app.surface,
  child: Builder(
    builder: (c) {
      void open(VoidCallback fn) {
        Navigator.pop(c);
        fn();
      }

      return SafeArea(
        child: ListView(
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
          children: [
            Row(
              children: [
                logo(app.icon, 42),
                gap(10),
                Expanded(child: heading(tr('مستمسكاتي', 'Mustamsakati'))),
                IconButton(
                  onPressed: () => Navigator.pop(c),
                  icon: const Icon(Icons.close),
                ),
              ],
            ),
            gap(22),
            tile(
              Icons.home_outlined,
              tr('مستمسكاتي', 'Home'),
              () => Navigator.pop(c),
            ),
            tile(
              Icons.inventory_2_outlined,
              tr('الأرشيف', 'Archive'),
              () => open(() => libraryView('pdf')),
              end: Badge(
                label: Text('${app.pdfs.length}'),
                backgroundColor: app.fill,
                textColor: app.color,
              ),
            ),
            tile(
              Icons.star_outline_rounded,
              tr('المفضلة', 'Favorites'),
              () => open(() => libraryView('fav')),
            ),
            tile(
              Icons.delete_outline_rounded,
              tr('سلة المحذوفات', 'Trash'),
              () => open(() => libraryView('trash')),
            ),
            const Divider(height: 28),
            tile(
              Icons.document_scanner_outlined,
              tr('إعدادات المسح', 'Scanner'),
              () => open(scanSettings),
            ),
            tile(
              Icons.print_outlined,
              tr('خيارات الطباعة', 'Print settings'),
              () => open(paperSettings),
            ),
            tile(
              Icons.palette_outlined,
              tr('المظهر ونوع الخط', 'Appearance & font'),
              () => open(appearance),
              sub: tr('لون الواجهة وأيقونة التطبيق', 'Theme and launcher icon'),
            ),
            tile(
              Icons.security_rounded,
              tr('الحماية والنسخ الاحتياطي', 'Security & backup'),
              () => open(security),
            ),
            tile(Icons.language, tr('اللغة', 'Language'), () => open(language)),
            tile(
              Icons.help_outline_rounded,
              tr('طريقة الاستخدام', 'Quick guide'),
              () => open(help),
            ),
            gap(14),
            panel(
              Row(
                children: [
                  Icon(Icons.cloud_off_outlined, size: 22, color: app.color),
                  gap(10),
                  Expanded(
                    child: hint(
                      tr(
                        'تتم المعالجة على هاتفك من دون رفع الصور إلى الإنترنت.',
                        'Your scans are processed on this phone, offline.',
                      ),
                    ),
                  ),
                ],
              ),
              color: app.fill,
            ),
          ],
        ),
      );
    },
  ),
);
Future<void> language() => sheet(
  () => tr('اللغة', 'Language'),
  (c) => Column(
    children: [
      for (final en in [false, true])
        tile(
          Icons.language,
          en ? 'English' : 'العربية',
          () {
            app.english = en;
            app.persist();
            Navigator.pop(c);
          },
          end: app.english == en
              ? Icon(Icons.check_circle, color: app.color)
              : null,
        ),
    ],
  ),
);
Future<void> help() => sheet(
  () => tr('طريقة الاستخدام', 'Quick guide'),
  (c) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final s in [
        tr(
          '١  ضع البطاقة على خلفية موحّدة ومختلفة عن لونها، واترك مسافة حول الأطراف.',
          '1  Use a contrasting background and leave space around all four edges.',
        ),
        tr(
          '٢  حرّك الزوايا أو منتصف أي ضلع لضبطه. اضغط مطوّلًا على المعاينة لمقارنة النتيجة بالأصل.',
          '2  Drag corners or edge handles. Hold the processed preview to compare.',
        ),
        tr(
          '٣  اضغط على مكان الوجه الخلفي لإضافته. اختر عدة بطاقات لإدخال صور متعددة بالتتابع.',
          '3  Tap the rear placeholder to add a back or batch import cards.',
        ),
        tr(
          '٤  حدّد ما تريد طباعته، وعاين الورقة. اختر الحجم الفعلي ١٠٠٪ في إعدادات الطابعة.',
          '4  Select documents and preview the sheet. Print at actual size (100%).',
        ),
      ])
        Padding(
          padding: const EdgeInsets.only(bottom: 16),
          child: Text(s, style: const TextStyle(height: 1.65)),
        ),
    ],
  ),
);
Future<void> appearance() async {
  String chosen = app.icon;
  await sheet(
    () => tr('المظهر ونوع الخط', 'Appearance & font'),
    (ctx) => StatefulBuilder(
      builder: (ctx, update) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            secondary: Icon(Icons.dark_mode_outlined, color: app.color),
            title: Text(tr('الوضع الليلي', 'Dark mode')),
            value: app.dark,
            onChanged: (v) {
              app.dark = v;
              app.persist();
            },
          ),
          gap(),
          heading(tr('لون الواجهة', 'App color'), size: 16),
          gap(10),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              for (int i = 0; i < 8; i++)
                Expanded(
                  child: Semantics(
                    label: tr(iconAr[i], iconNames[i]),
                    selected: app.accent == i,
                    button: true,
                    child: InkResponse(
                      onTap: () => app.set('accent', i),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 3,
                          vertical: 5,
                        ),
                        child: AspectRatio(
                          aspectRatio: 1,
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              shape: BoxShape.circle,
                              color: Color(
                                (app.dark ? darkColors : lightColors)[i],
                              ),
                            ),
                            child: app.accent == i
                                ? Icon(
                                    Icons.check,
                                    size: 19,
                                    color: app.dark
                                        ? Colors.black
                                        : Colors.white,
                                  )
                                : null,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
          const Divider(height: 30),
          heading(tr('لون أيقونة التطبيق', 'App icon color'), size: 16),
          gap(6),
          hint(
            tr(
              'قد يستغرق تحديث الأيقونة على شاشة الهاتف بضع ثوانٍ.',
              'Your home screen may take a moment to refresh.',
            ),
          ),
          gap(),
          GridView.count(
            physics: const NeverScrollableScrollPhysics(),
            shrinkWrap: true,
            crossAxisCount: 4,
            mainAxisSpacing: 7,
            crossAxisSpacing: 7,
            childAspectRatio: .86,
            children: [
              for (final i in [7, 0, 1, 2, 3, 4, 5, 6])
                Builder(
                  builder: (_) {
                    final name = iconNames[i], selected = chosen == name;
                    return Semantics(
                      selected: selected,
                      button: true,
                      child: InkWell(
                        key: ValueKey('icon-$name'),
                        borderRadius: BorderRadius.circular(15),
                        onTap: () => update(() => chosen = name),
                        child: AnimatedContainer(
                          duration: const Duration(milliseconds: 130),
                          decoration: BoxDecoration(
                            borderRadius: BorderRadius.circular(15),
                            color: selected
                                ? app.color.withValues(alpha: .13)
                                : app.fill,
                            border: Border.all(
                              width: 1.5,
                              color: selected ? app.color : Colors.transparent,
                            ),
                          ),
                          child: Stack(
                            children: [
                              Center(
                                child: FittedBox(
                                  fit: BoxFit.scaleDown,
                                  child: Padding(
                                    padding: const EdgeInsets.all(6),
                                    child: Column(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        logo(name, 49),
                                        gap(4),
                                        Text(
                                          tr(iconAr[i], name),
                                          style: const TextStyle(
                                            fontSize: 12,
                                            fontWeight: FontWeight.w600,
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                              ),
                              if (selected)
                                PositionedDirectional(
                                  top: 2,
                                  end: 2,
                                  child: Icon(
                                    Icons.check_circle,
                                    color: app.color,
                                    size: 17,
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ),
                    );
                  },
                ),
            ],
          ),
          gap(12),
          FilledButton.icon(
            key: const Key('apply-icon'),
            onPressed: () async {
              if (chosen != app.icon) {
                final String? actual = await work<String>(
                  () async => await invoke('icon', {'icon': chosen}) as String,
                  error: tr(
                    'تعذّر تغيير أيقونة الشاشة الرئيسية.',
                    'Could not change launcher icon.',
                  ),
                );
                if (actual == null) return;
                app.icon = actual;
                app.refresh();
              }
              if (ctx.mounted) Navigator.pop(ctx);
            },
            icon: const Icon(Icons.check),
            label: Text(tr('تطبيق لون الأيقونة', 'Apply icon color')),
          ),
          const Divider(height: 28),
          heading(tr('نوع الخط', 'Typeface'), size: 16),
          gap(8),
          DropdownButtonFormField<int>(
            initialValue: app.font,
            isExpanded: true,
            items: [
              for (int i = 0; i < fonts.length; i++)
                DropdownMenuItem(
                  value: i,
                  child: Text(
                    fonts.values.elementAt(i),
                    style: TextStyle(fontFamily: fonts.keys.elementAt(i)),
                  ),
                ),
            ],
            onChanged: (v) {
              if (v != null) {
                app.font = v;
                app.persist();
              }
            },
          ),
          gap(16),
          Row(
            children: [
              Expanded(child: heading(tr('حجم الخط', 'Font size'), size: 16)),
              Text('${app.scale}%'),
            ],
          ),
          Slider(
            value: app.scale.toDouble(),
            min: 85,
            max: 125,
            divisions: 8,
            onChanged: (v) {
              app.scale = v.round();
              app.refresh();
            },
            onChangeEnd: (_) => app.persist(),
          ),
        ],
      ),
    ),
  );
}

List<String> get filters => [
  tr('السكنر', 'Scanner'),
  tr('تخفيف الظلال', 'Reduce shadows'),
  tr('الوضوح', 'Clarity'),
  tr('تنظيف البقع', 'Reduce spots'),
];
Widget sliders(List<int> values, void Function(int, int) update) => Column(
  children: [
    for (int i = 0; i < 4; i++)
      Row(
        children: [
          SizedBox(
            width: 104,
            child: Text(filters[i], style: const TextStyle(fontSize: 13)),
          ),
          Expanded(
            child: Slider(
              value: values[i].toDouble(),
              min: 0,
              max: 100,
              divisions: 100,
              onChanged: (v) => update(i, v.round()),
            ),
          ),
          SizedBox(
            width: 35,
            child: Text('${values[i]}', textAlign: TextAlign.center),
          ),
        ],
      ),
  ],
);
Future<void> scanSettings() async {
  var values = app.strength;
  await sheet(
    () => tr('إعدادات المسح', 'Scanner'),
    (ctx) => StatefulBuilder(
      builder: (ctx, rebuild) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(tr('تحديد تلقائي للحواف', 'Detect edges')),
            value: app.options['detect'] ?? true,
            onChanged: (v) => app.set('detect', v),
          ),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(tr('تحسين تلقائي عند المسح', 'Auto enhance')),
            value: app.options['enhance'] ?? true,
            onChanged: (v) => app.set('enhance', v),
          ),
          hint(
            tr(
              'تطبّق هذه القيم على الصور الجديدة. تقدر تغيّرها لكل صورة على حدة.',
              'Defaults for new scans. Adjust each photo separately in the editor.',
            ),
          ),
          sliders(values, (i, v) => rebuild(() => values[i] = v)),
          TextButton(
            onPressed: () => rebuild(() => values = [22, 32, 14, 18]),
            child: Text(tr('استعادة القيم الهادئة', 'Restore gentle defaults')),
          ),
          action(Icons.check, tr('حفظ', 'Save'), () {
            app.set('strength', values);
            Navigator.pop(ctx);
          }, main: true),
        ],
      ),
    ),
  );
}

Future<void> security() => sheet(
  () => tr('الحماية والنسخ الاحتياطي', 'Security & backup'),
  (c) => Column(
    children: [
      SwitchListTile(
        contentPadding: EdgeInsets.zero,
        title: Text(tr('قفل التطبيق', 'App lock')),
        subtitle: hint(
          tr(
            'بصمة الإصبع أو رمز قفل الهاتف',
            'Use biometrics or phone passcode',
          ),
        ),
        value: app.lock,
        onChanged: (v) async {
          final ok = await work(() async => await invoke('auth') == true);
          if (ok == true) {
            app.lock = v;
            app.persist();
          } else {
            notify(
              tr(
                'تأكّد من تفعيل قفل الهاتف.',
                'Check your screen lock settings.',
              ),
            );
          }
        },
      ),
      SwitchListTile(
        contentPadding: EdgeInsets.zero,
        title: Text(tr('منع تصوير الشاشة', 'Block screenshots')),
        value: app.secure,
        onChanged: (v) {
          app.secure = v;
          app.persist();
        },
      ),
      const Divider(),
      tile(
        Icons.lock_outline,
        tr('تصدير نسخة مشفّرة', 'Export encrypted backup'),
        backup,
        sub: tr(
          'الصور والمستندات وملفات PDF المحلية',
          'Local images, documents and PDFs',
        ),
      ),
      tile(
        Icons.restore,
        tr('استعادة نسخة احتياطية', 'Restore backup'),
        restore,
      ),
    ],
  ),
);
Future<String?> newPassword() async {
  final pw = await input(tr('كلمة المرور', 'Password'), password: true);
  if (pw == null) return null;
  final repeat = await input(
    tr('تأكيد كلمة المرور', 'Repeat password'),
    password: true,
  );
  if (pw != repeat) {
    if (repeat != null)
      notify(tr('كلمتا المرور غير متطابقتين.', 'Passwords do not match.'));
    return null;
  }
  return pw;
}

Future<void> backup() async {
  final pw = await newPassword();
  if (pw == null) return;
  await work(() async {
    final path = await invoke('backup', {'password': pw});
    try {
      if (await invoke('export', {
            'path': path,
            'name':
                'Mustamsakati-${DateTime.now().toIso8601String().substring(0, 10)}.msk',
          }) ==
          true)
        notify(tr('تم تصدير النسخة.', 'Backup exported.'));
    } finally {
      await invoke('discard', {'path': path});
    }
  });
}

Future<void> restore() async {
  if (await work(() async => await invoke('restore')) != true) return;
  final password = await input(
    tr('كلمة المرور للنسخة المشفّرة', 'Password if encrypted'),
    password: true,
    optional: true,
  );
  if (password == null) return;
  final summary = await work(
    () async => await invoke('prepare', {'password': password}),
    error: tr(
      'كلمة المرور خاطئة أو النسخة تالفة.',
      'Incorrect password or invalid backup.',
    ),
  );
  if (summary == null) return;
  final accept = await confirm(
    tr('استعادة النسخة؟', 'Restore backup?'),
    tr(
      'سيُضاف ${summary[0]} مستمسك و${summary[1]} ملف PDF.',
      'Add ${summary[0]} documents and ${summary[1]} PDFs.',
    ),
    tr('استعادة', 'Restore'),
  );
  await work(() async {
    await invoke('apply', {'accept': accept});
    if (accept) await app.load(initial: true);
  });
}
