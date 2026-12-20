part of 'main.dart';

int copies(Doc d) => (app.options['copies.${d.id}'] as int? ?? 1).clamp(1, 20);
String folder(Doc d) => app.options['folder.${d.id}'] ?? '';
List<String> get folders => app.ids('folders').toList()..sort();
Future<void> makeFolder() async {
  final name = await input(tr('اسم المجلد الجديد', 'New folder name'));
  if (name != null) app.set('folders', ({...folders, name}).toList());
}

Future<void> details(Doc d) async {
  var category = d.category, name = d.title, group = folder(d);
  int revision = 0;
  final ok = await sheet<bool>(
    () => tr('الاسم والنوع والمجلد', 'Document details'),
    (c) => StatefulBuilder(
      builder: (c, update) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          TextFormField(
            key: ValueKey('name$revision'),
            initialValue: name,
            maxLength: 100,
            onChanged: (v) => name = v,
            decoration: InputDecoration(labelText: tr('اسم المستمسك', 'Name')),
          ),
          TextButton.icon(
            onPressed: () => update(() {
              name =
                  '${localTitle(category)} · ${DateTime.fromMillisecondsSinceEpoch(d.date).toString().substring(0, 10)}';
              revision++;
            }),
            icon: const Icon(Icons.auto_awesome),
            label: Text(tr('اقتراح اسم بالتاريخ', 'Suggest dated name')),
          ),
          gap(),
          chooseType(
            category,
            (v) => update(() {
              if (name == category) {
                name = v;
                revision++;
              }
              category = v;
            }),
          ),
          gap(),
          TextFormField(
            key: ValueKey('folder$revision'),
            initialValue: group,
            onChanged: (v) => group = v,
            maxLength: 100,
            decoration: InputDecoration(
              prefixIcon: const Icon(Icons.folder_outlined),
              labelText: tr(
                'اختر مجلدًا أو اكتب اسمًا جديدًا',
                'Choose or create a folder',
              ),
            ),
          ),
          Wrap(
            spacing: 7,
            children: [
              for (final f in ['', ...folders])
                ActionChip(
                  label: Text(f.isEmpty ? tr('بلا مجلد', 'None') : f),
                  onPressed: () => update(() {
                    group = f;
                    revision++;
                  }),
                ),
            ],
          ),
          gap(),
          action(
            Icons.check,
            tr('حفظ', 'Save'),
            () => Navigator.pop(c, true),
            main: true,
          ),
        ],
      ),
    ),
  );
  if (ok != true) return;
  await work(() async {
    await invoke('rename', {
      'id': d.id,
      'title': name.trim().isEmpty ? category : name.trim(),
      'category': category,
    });
    app.options['folder.${d.id}'] = group.trim();
    if (group.trim().isNotEmpty)
      app.options['folders'] = ({...folders, group.trim()}).toList();
    await app.persist();
    await app.load();
  });
}

Future<void> countCopies(Doc d) async {
  int count = copies(d);
  final result = await sheet<int>(
    () => tr('عدد النسخ', 'Copies'),
    (c) => StatefulBuilder(
      builder: (c, update) => Column(
        children: [
          heading(d.name, size: 16),
          gap(),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              IconButton(
                onPressed: count > 1 ? () => update(() => count--) : null,
                icon: const Icon(Icons.remove_circle_outline),
              ),
              gap(),
              heading('$count', size: 25),
              gap(),
              IconButton(
                onPressed: count < 20 ? () => update(() => count++) : null,
                icon: const Icon(Icons.add_circle_outline),
              ),
            ],
          ),
          Slider(
            value: count.toDouble(),
            min: 1,
            max: 20,
            divisions: 19,
            onChanged: (v) => update(() => count = v.round()),
          ),
          action(
            Icons.check,
            tr('تم', 'Done'),
            () => Navigator.pop(c, count),
            main: true,
          ),
        ],
      ),
    ),
  );
  if (result != null) app.set('copies.${d.id}', result);
}

Widget thumbnail(Doc d, {double width = 61}) => app.private
    ? SizedBox(
        width: width,
        height: width * .65,
        child: const Icon(Icons.visibility_off_outlined),
      )
    : ClipRRect(
        borderRadius: BorderRadius.circular(7),
        child: Image.file(
          File(d.pages.first),
          width: width,
          height: width * .65,
          fit: BoxFit.cover,
          cacheWidth: 180,
          errorBuilder: (_, _, _) =>
              const Icon(Icons.image_not_supported_outlined),
        ),
      );

Widget archiveItem(Doc d) => panel(
  Row(
    children: [
      InkWell(onTap: () => editDoc(d, 0), child: thumbnail(d)),
      gap(9),
      Expanded(
        child: InkWell(
          onTap: () => editDoc(d, 0),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                d.name,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontWeight: FontWeight.bold),
              ),
              hint(folder(d).isEmpty ? localTitle(d.category) : folder(d)),
            ],
          ),
        ),
      ),
      IconButton(
        tooltip: tr('المفضلة', 'Favorite'),
        onPressed: () => app.toggle('fav', d.id),
        icon: Icon(
          app.ids('fav').contains(d.id) ? Icons.star : Icons.star_outline,
          color: app.color,
        ),
      ),
      IconButton(
        tooltip: tr('الخيارات', 'Options'),
        onPressed: () => docMenu(d),
        icon: const Icon(Icons.more_horiz),
      ),
    ],
  ),
  pad: 10,
);

Future<String?> samplePath(String id, {int variant = 0}) => work(() async {
  final bytes = await rootBundle.load('assets/samples/$id.jpg');
  return await invoke('sample', {
        'variant': variant,
        'image': bytes.buffer.asUint8List(
          bytes.offsetInBytes,
          bytes.lengthInBytes,
        ),
      })
      as String;
});

Future<void> loadSamples() async {
  if (app.ids('demo').any((id) => app.active.any((d) => d.id == id))) return;
  for (final (category, images) in [
    (types[0], ['00', '01']),
    (types[1], ['10']),
  ]) {
    Doc? doc;
    for (final image in images) {
      final path = await samplePath(image);
      if (path == null) return;
      try {
        final result = await work(() async {
          final args = <String, dynamic>{
            'id': doc?.id,
            'title': category,
            'category': category,
            'index': -1,
            'source': path,
            'camera': false,
            'card': true,
          };
          final data = await analyzeImage(args);
          if (data == null) return null;
          return Doc(
            asMap(
              await invoke('save', {
                ...args,
                'quad': data['auto'],
                'turns': 0,
                'strength': app.strength,
                'mode': 0,
              }),
            ),
          );
        });
        if (result == null) return;
        doc = result;
        app.selected.add(result.id);
        app.options['demo'] = [...app.ids('demo'), result.id];
        await app.persist();
        await app.load();
      } finally {
        await invoke('discard', {'path': path});
      }
    }
  }
}

Future<void> removeSamples() async {
  if (!await confirm(
    tr('إزالة النماذج؟', 'Remove samples?'),
    tr(
      'تنتقل النماذج وحدها إلى السلة. تبقى مستمسكاتك في القائمة.',
      'Only sample cards move to Trash.',
    ),
    tr('إزالة', 'Remove'),
  ))
    return;
  final ids = app.ids('demo');
  app.selected.removeAll(ids);
  app.set('trash', ({...app.ids('trash'), ...ids}).toList());
}

Future<bool> passwordGate(String op, String password) async =>
    await work(
      () async =>
          await invoke('archivePass', {
            'operation': op,
            'password': password,
          }) ==
          true,
    ) ??
    false;
Future<void> manageGate() async {
  final active = app.pass;
  final pw = active
      ? await input(tr('كلمة سر الأرشيف', 'Archive password'), password: true)
      : await newPassword();
  if (pw == null) return;
  if (!await passwordGate(active ? 'remove' : 'set', pw)) {
    notify(tr('تعذّر تأكيد كلمة السر.', 'Could not verify password.'));
    return;
  }
  app.pass = !active;
  app.refresh();
}

class PasswordScreen extends StatefulWidget {
  const PasswordScreen({super.key});
  @override
  State<PasswordScreen> createState() => _PasswordScreenState();
}

class _PasswordScreenState extends State<PasswordScreen> {
  final controller = TextEditingController();
  bool invalid = false;
  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    if (app.busy) return;
    if (!await passwordGate('check', controller.text)) {
      if (mounted) setState(() => invalid = true);
      return;
    }
    if (!mounted) return;
    controller.clear();
    if (app.lock) {
      await app.unlock();
    } else {
      await work(() async {
        await app.load(initial: app.docs.isEmpty);
        app.locked = false;
      });
    }
  }

  @override
  Widget build(BuildContext context) => Material(
    color: app.bg,
    child: SafeArea(
      child: Center(
        child: SingleChildScrollView(
          padding: EdgeInsets.fromLTRB(
            28,
            16,
            28,
            16 + MediaQuery.viewInsetsOf(context).bottom,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              logo(app.icon, 76),
              gap(),
              heading(tr('فتح مستمسكاتي', 'Unlock archive')),
              gap(),
              TextField(
                controller: controller,
                obscureText: true,
                enableSuggestions: false,
                autocorrect: false,
                onSubmitted: (_) => submit(),
                decoration: InputDecoration(
                  labelText: tr('كلمة سر الأرشيف', 'Archive password'),
                  errorText: invalid
                      ? tr('كلمة السر غير صحيحة', 'Incorrect password')
                      : null,
                ),
              ),
              gap(),
              action(Icons.lock_open, tr('فتح', 'Unlock'), submit, main: true),
            ],
          ),
        ),
      ),
    ),
  );
}
