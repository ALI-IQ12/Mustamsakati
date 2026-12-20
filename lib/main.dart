import 'dart:async';
import 'dart:ui' show ImageFilter;
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_localizations/flutter_localizations.dart';

part 'home.dart';
part 'studio.dart';
part 'desk.dart';
part 'review.dart';
part 'organize.dart';
part 'enhance.dart';
part 'printer.dart';
part 'settings.dart';
part 'scan.dart';
part 'printing.dart';

const bridge = MethodChannel('iq.mustamsakati/mobile');
typedef Data = Map<String, dynamic>;
Data asMap(dynamic value) => Map<String, dynamic>.from(value as Map);
final nav = GlobalKey<NavigatorState>();
final messages = GlobalKey<ScaffoldMessengerState>();
final app = Library();
String tr(String ar, String en) => app.english ? en : ar;
const fonts = {
  'IBMPlexSansArabic': 'آي بي إم بلكس',
  'tajawal': 'تجوال',
  'cairo': 'القاهرة',
  'almarai': 'المراعي',
  'notosansarabic': 'نوتو سانس',
  'notokufiarabic': 'نوتو كوفي',
  'notonaskharabic': 'نوتو نسخ',
  'amiri': 'أميري',
  'changa': 'شانغا',
  'elmessiri': 'المسيري',
};
const nativeFonts = [
  'IBM',
  'TAJAWAL',
  'CAIRO',
  'ALMARAI',
  'NOTOSANSARABIC',
  'NOTOKUFIARABIC',
  'NOTONASKHARABIC',
  'AMIRI',
  'CHANGA',
  'ELMESSIRI',
];
const iconNames = [
  'blue',
  'violet',
  'jade',
  'coral',
  'amber',
  'rose',
  'cyan',
  'graphite',
];
const iconAr = [
  'أزرق',
  'بنفسجي',
  'زمردي',
  'مرجاني',
  'برتقالي',
  'وردي',
  'سماوي',
  'فحمي',
];
const lightColors = [
  0xff2048a6,
  0xff7736bd,
  0xff087b69,
  0xffba3640,
  0xff8a5d16,
  0xffb21f71,
  0xff006b91,
  0xff43536b,
];
const darkColors = [
  0xff94beff,
  0xffc9acff,
  0xff79e6ca,
  0xffff9c94,
  0xffebcb8b,
  0xffffa6ce,
  0xff7ae1fa,
  0xffc6d3e5,
];
const types = [
  'البطاقة الوطنية',
  'بطاقة السكن',
  'جواز السفر',
  'البطاقة التموينية',
  'الباج الوظيفي',
  'البطاقة البنكية',
  'سنوية السيارة',
  'إجازة السوق',
  'عقد أو مستند رسمي',
];
const englishTypes = [
  'National ID',
  'Residence card',
  'Passport',
  'Ration card',
  'Employee ID',
  'Bank card',
  'Car registration',
  'Driving licence',
  'Official document',
];
const typeIcons = [
  Icons.badge_outlined,
  Icons.home_outlined,
  Icons.public,
  Icons.table_chart_outlined,
  Icons.assignment_ind_outlined,
  Icons.credit_card,
  Icons.directions_car_outlined,
  Icons.drive_eta_outlined,
  Icons.article_outlined,
];
String localTitle(String title) {
  int i = types.indexOf(title);
  return i < 0 ? title : tr(title, englishTypes[i]);
}

bool isCard(String category) => ![2, 3, 8].contains(types.indexOf(category));
void notify(String text) {
  messages.currentState
    ?..clearSnackBars()
    ..showSnackBar(
      SnackBar(
        content: Text(text),
        behavior: SnackBarBehavior.floating,
        duration: const Duration(seconds: 3),
      ),
    );
}

Future<dynamic> invoke(String name, [Data? args]) async {
  final external = [
    'camera',
    'gallery',
    'export',
    'restore',
    'auth',
  ].contains(name);
  if (external) app.external++;
  try {
    return await bridge.invokeMethod(name, args);
  } finally {
    if (external) app.external--;
  }
}

Future<T?> work<T>(Future<T> Function() action, {String? error}) async {
  if (app.busy) return null;
  app.busy = true;
  app.refresh();
  try {
    return await action();
  } catch (e) {
    notify(
      error ??
          tr(
            'تعذّر إكمال العملية. تحقّق من الملف والمساحة المتاحة.',
            'Unable to complete the action. Check the file and available storage.',
          ),
    );
    return null;
  } finally {
    app.busy = false;
    app.refresh();
  }
}

class Doc {
  final String id, title, category;
  final List<String> pages;
  final double width, height;
  final int date;
  Doc(Data m)
    : id = m['id'],
      title = m['title'],
      category = m['category'],
      pages = List<String>.from(m['pages']),
      width = m['width'],
      height = m['height'],
      date = m['date'];
  bool get card => isCard(category);
  String get name => localTitle(title);
  String face(int i) => card && i < 2
      ? (i == 0 ? tr('الوجه الأمامي', 'Front') : tr('الوجه الخلفي', 'Back'))
      : tr('الصفحة ${i + 1}', 'Page ${i + 1}');
}

class Library extends ChangeNotifier {
  bool ready = false,
      failed = false,
      busy = false,
      locked = false,
      secure = true,
      lock = false,
      english = false;
  int external = 0, scale = 100, font = 0;
  String icon = 'graphite';
  Data options = {};
  List<Doc> docs = [];
  List<Data> pdfs = [];
  final selected = <String>{};
  bool dark = true, hidden = false, pass = false;
  int get accent => options['accent'] ?? 0;
  int get design => options['design'] ?? 1;
  bool get private => options['private'] == true;
  bool get quick => options['quick'] == true;
  double get radius => const [22.0, 13.0, 25.0][design];
  Color get color => design == 2 && accent == 4 && !dark
      ? const Color(0xff675025)
      : Color((dark ? darkColors : lightColors)[accent]);
  Color get tint => Color.alphaBlend(color.withValues(alpha: .10), surface);
  Color get ink => dark
      ? const Color(0xfff7f9f9)
      : Color(const [0xff112637, 0xff101e42, 0xff2f2333][design]);
  Color get surface => dark ? const Color(0xff121315) : Colors.white;
  Color get bg => dark
      ? Colors.black
      : Color(const [0xfff4f7fa, 0xffeef3fb, 0xfff8f5f0][design]);
  Color get sub => dark ? const Color(0xffafb6be) : const Color(0xff5a6a7c);
  Color get line => dark ? const Color(0xff26272b) : const Color(0xffe1e8ed);
  Color get fill => dark ? const Color(0xff1a1b1e) : const Color(0xfff4f7fa);
  Set<String> ids(String key) => Set<String>.from(options[key] ?? []);
  List<Doc> get active =>
      docs.where((d) => !ids('trash').contains(d.id)).toList();
  List<Doc> get queue => active.where((d) => selected.contains(d.id)).toList();
  List<int> get strength =>
      tuning(options['strength'] ?? [22, 32, 14, 18, 5, 14]);
  void refresh() => notifyListeners();
  Future<void> init() async {
    failed = false;
    try {
      final s = asMap(await invoke('settings'));
      icon = s['icon'];
      english = s['english'];
      secure = s['secure'];
      lock = s['lock'];
      pass = s['pass'] == true;
      locked = lock || pass;
      font = nativeFonts.indexOf(s['font']).clamp(0, 9);
      options = asMap(jsonDecode(s['options']));
      scale = s['size'];
      dark = options['dark'] ?? false;
      options.putIfAbsent('burst', () => true);
      options.putIfAbsent('buzz', () => true);
      if (!locked) await load(initial: true);
      ready = true;
    } catch (e) {
      failed = true;
    }
    refresh();
  }

  Future<void> load({bool initial = false}) async {
    final data = asMap(await invoke('documents'));
    _checks.clear();
    final order = List<String>.from(options['order'] ?? []);
    docs = (data['docs'] as List).map((m) => Doc(asMap(m))).toList();
    pdfs = (data['archive'] as List).map(asMap).toList();
    if (order.isNotEmpty) {
      final map = {for (final d in docs) d.id: d};
      docs = [
        for (final id in order)
          if (map.containsKey(id)) map.remove(id)!,
        ...map.values,
      ];
    }
    final live = active.map((d) => d.id).toSet();
    selected.removeWhere((id) => !live.contains(id));
    if (initial) {
      selected.clear();
      selected.addAll(
        options.containsKey('selection')
            ? ids('selection').intersection(live)
            : live,
      );
    }
    refresh();
  }

  Future<void> persist() async {
    options['dark'] = dark;
    if (ready && !locked) options['selection'] = selected.toList();
    refresh();
    await invoke('preferences', {
      'options': jsonEncode(options),
      'font': nativeFonts[font],
      'size': scale,
      'secure': secure,
      'lock': lock,
      'english': english,
    });
  }

  void set(String key, dynamic value) {
    options[key] = value;
    persist();
  }

  void toggle(String key, String id) {
    final values = ids(key);
    if (!values.remove(id)) values.add(id);
    if (key == 'trash') {
      if (values.contains(id)) {
        selected.remove(id);
      } else {
        selected.add(id);
      }
    }
    set(key, values.toList());
  }

  Future<void> unlock() async {
    await work(() async {
      if (await invoke('auth') == true) {
        await load(initial: docs.isEmpty);
        locked = false;
      }
    });
  }
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const Mustamsakati());
  app.init();
}

class Mustamsakati extends StatefulWidget {
  const Mustamsakati({super.key});
  @override
  State<Mustamsakati> createState() => _AppState();
}

class _AppState extends State<Mustamsakati> with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (app.options['shield'] == true &&
        app.hidden != (state != AppLifecycleState.resumed)) {
      app.hidden = state != AppLifecycleState.resumed;
      app.refresh();
    }
    if (state == AppLifecycleState.paused &&
        app.external == 0 &&
        (app.lock || app.pass)) {
      app.locked = true;
      app.refresh();
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: app,
    builder: (context, _) {
      final br = app.dark ? Brightness.dark : Brightness.light;
      final scheme = ColorScheme.fromSeed(seedColor: app.color, brightness: br)
          .copyWith(
            primary: app.color,
            onPrimary: app.dark ? const Color(0xff091917) : Colors.white,
            surface: app.surface,
            onSurface: app.ink,
            outlineVariant: app.line,
          );
      return MaterialApp(
        navigatorKey: nav,
        scaffoldMessengerKey: messages,
        debugShowCheckedModeBanner: false,
        title: 'مستمسكاتي',
        locale: Locale(app.english ? 'en' : 'ar'),
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        supportedLocales: const [Locale('ar'), Locale('en')],
        theme: ThemeData(
          useMaterial3: true,
          brightness: br,
          colorScheme: scheme,
          fontFamily: fonts.keys.elementAt(app.font),
          scaffoldBackgroundColor: app.bg,
          dividerColor: app.line,
          appBarTheme: AppBarTheme(
            backgroundColor: app.bg,
            surfaceTintColor: Colors.transparent,
            centerTitle: false,
            titleTextStyle: TextStyle(
              fontFamily: fonts.keys.elementAt(app.font),
              color: scheme.onSurface,
              fontWeight: FontWeight.w700,
              fontSize: 20,
            ),
          ),
          inputDecorationTheme: InputDecorationTheme(
            filled: true,
            fillColor: app.bg,
            border: OutlineInputBorder(
              borderRadius: BorderRadius.circular(14),
              borderSide: BorderSide(color: app.line),
            ),
          ),
          iconButtonTheme: IconButtonThemeData(
            style: IconButton.styleFrom(minimumSize: const Size(44, 44)),
          ),
          filledButtonTheme: FilledButtonThemeData(
            style: FilledButton.styleFrom(
              minimumSize: const Size(44, 50),
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(15),
              ),
              textStyle: TextStyle(
                fontWeight: FontWeight.w700,
                fontFamily: fonts.keys.elementAt(app.font),
                fontSize: 15,
              ),
            ),
          ),
        ),
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(
            context,
          ).copyWith(textScaler: TextScaler.linear(app.scale / 100)),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (child != null) child,
              if (app.locked && app.pass)
                const PasswordScreen()
              else if (app.locked)
                Material(
                  color: app.bg,
                  child: Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        logo(app.icon, 82),
                        const SizedBox(height: 24),
                        FilledButton.icon(
                          onPressed: app.unlock,
                          icon: const Icon(Icons.fingerprint),
                          label: Text(tr('فتح مستمسكاتي', 'Unlock')),
                        ),
                      ],
                    ),
                  ),
                ),
              if (app.hidden) ColoredBox(color: app.bg),
              if (app.busy) ...[
                const ModalBarrier(dismissible: false, color: Colors.black38),
                const Center(child: CircularProgressIndicator()),
              ],
            ],
          ),
        ),
        home: const Home(),
      );
    },
  );
}

Widget heading(String label, {double size = 19}) => Text(
  label,
  style: TextStyle(fontSize: size, fontWeight: FontWeight.w700),
);
Widget hint(String label) =>
    Text(label, style: TextStyle(color: app.sub, fontSize: 12, height: 1.55));
Widget panel(Widget child, {double pad = 14, Color? color}) => Container(
  padding: EdgeInsets.all(pad),
  decoration: BoxDecoration(
    color: color ?? app.surface,
    borderRadius: BorderRadius.circular(app.radius),
    border: Border.all(color: app.line),
  ),
  child: child,
);
Widget gap([double n = 12]) => SizedBox(width: n, height: n);
Widget action(
  IconData icon,
  String text,
  VoidCallback? onTap, {
  bool main = false,
}) => FilledButton.icon(
  style: main
      ? null
      : FilledButton.styleFrom(
          backgroundColor: app.fill,
          foregroundColor: app.dark ? Colors.white : Colors.black87,
          side: BorderSide(color: app.line),
        ),
  onPressed: onTap,
  icon: Icon(icon, size: 20),
  label: Text(text, maxLines: 1, overflow: TextOverflow.ellipsis),
);
Widget bar(List<Widget> children) => DecoratedBox(
  decoration: BoxDecoration(
    color: app.bg,
    border: Border(top: BorderSide(color: app.line)),
  ),
  child: SafeArea(
    top: false,
    minimum: const EdgeInsets.fromLTRB(14, 11, 14, 11),
    child: Row(children: children),
  ),
);
Widget tile(
  IconData icon,
  String label,
  VoidCallback onTap, {
  String? sub,
  bool danger = false,
  Widget? end,
}) => ListTile(
  contentPadding: const EdgeInsets.symmetric(horizontal: 8),
  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
  leading: Container(
    padding: const EdgeInsets.all(8),
    decoration: BoxDecoration(
      color: app.tint,
      borderRadius: BorderRadius.circular(12),
    ),
    child: Icon(icon, size: 20, color: danger ? Colors.redAccent : app.color),
  ),
  title: Text(
    label,
    style: TextStyle(
      fontWeight: FontWeight.w600,
      fontSize: 15,
      color: danger ? Colors.redAccent : null,
    ),
  ),
  subtitle: sub == null ? null : hint(sub),
  onTap: onTap,
  trailing: end,
);
Future<T?> sheet<T>(
  String Function() title,
  Widget Function(BuildContext) body,
) => showModalBottomSheet<T>(
  context: nav.currentContext!,
  isScrollControlled: true,
  useSafeArea: true,
  backgroundColor: Colors.transparent,
  barrierColor: app.dark ? Colors.black54 : const Color(0x77111d36),
  builder: (ctx) => BackdropFilter(
    filter: ImageFilter.blur(sigmaX: 3.3, sigmaY: 3.3),
    child: ListenableBuilder(
      listenable: app,
      builder: (ctx, _) => Container(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(ctx).height * .93,
        ),
        decoration: BoxDecoration(
          color: app.surface,
          borderRadius: const BorderRadius.vertical(top: Radius.circular(28)),
        ),
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(ctx).bottom),
        child: SafeArea(
          top: false,
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(18, 10, 18, 20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                Center(
                  child: Container(
                    width: 42,
                    height: 4,
                    decoration: BoxDecoration(
                      color: app.line,
                      borderRadius: BorderRadius.circular(8),
                    ),
                  ),
                ),
                gap(6),
                Row(
                  children: [
                    Expanded(child: heading(title(), size: 20)),
                    IconButton(
                      style: IconButton.styleFrom(
                        backgroundColor: app.fill,
                        minimumSize: const Size(46, 46),
                      ),
                      onPressed: () => Navigator.pop(ctx),
                      icon: const Icon(Icons.close_rounded, size: 20),
                    ),
                  ],
                ),
                gap(8),
                body(ctx),
              ],
            ),
          ),
        ),
      ),
    ),
  ),
);
Future<bool> confirm(
  String title,
  String body,
  String label, {
  bool danger = false,
}) async =>
    await showDialog<bool>(
      context: nav.currentContext!,
      builder: (c) => AlertDialog(
        title: heading(title),
        content: Text(body),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(tr('إلغاء', 'Cancel')),
          ),
          FilledButton(
            style: danger
                ? FilledButton.styleFrom(
                    backgroundColor: const Color(0xffc73242),
                    foregroundColor: Colors.white,
                  )
                : null,
            onPressed: () => Navigator.pop(c, true),
            child: Text(label),
          ),
        ],
      ),
    ) ??
    false;
Future<String?> input(
  String title, {
  String initial = '',
  bool password = false,
  bool optional = false,
}) async {
  String value = initial;
  return showDialog<String>(
    context: nav.currentContext!,
    builder: (c) => StatefulBuilder(
      builder: (c, update) => AlertDialog(
        title: heading(title),
        content: TextFormField(
          initialValue: value,
          autofocus: true,
          obscureText: password,
          maxLength: password ? 60 : 100,
          decoration: InputDecoration(
            hintText: password
                ? tr('٦ أحرف على الأقل', 'At least 6 characters')
                : null,
          ),
          onChanged: (s) => update(() => value = s),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c),
            child: Text(tr('إلغاء', 'Cancel')),
          ),
          FilledButton(
            onPressed:
                (optional && value.isEmpty ||
                    (password ? value.length >= 6 : value.trim().isNotEmpty))
                ? () => Navigator.pop(c, password ? value : value.trim())
                : null,
            child: Text(tr('تم', 'Done')),
          ),
        ],
      ),
    ),
  );
}

Future<T?> page<T>(Widget child) => nav.currentState!.push<T>(
  MaterialPageRoute(
    builder: (context) => ListenableBuilder(
      listenable: app,
      builder: (_, _) => Builder(builder: (_) => child),
    ),
  ),
);
