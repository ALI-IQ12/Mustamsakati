import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mustamsakati/main.dart';

void main() {
  test(
    'each side moves both endpoints together and stops at the image boundary',
    () {
      final q = decodeQuad([.1, .1, .9, .1, .9, .9, .1, .9]);
      for (int i = 0; i < 4; i++) {
        final next = moved(q, 4 + i, const Offset(.4, .3));
        expect(
          next[i].dx - q[i].dx,
          closeTo(next[(i + 1) % 4].dx - q[(i + 1) % 4].dx, 1e-7),
        );
        expect(
          next[i].dy - q[i].dy,
          closeTo(next[(i + 1) % 4].dy - q[(i + 1) % 4].dy, 1e-7),
        );
        expect(next[(i + 2) % 4], q[(i + 2) % 4]);
        expect(valid(next), isTrue);
        expect(handle(q, i + 4), (q[i] + q[(i + 1) % 4]) / 2);
      }
      expect(moved(q, 0, const Offset(1, 1)), q);
      var spun = q;
      for (int i = 0; i < 4; i++) {
        spun = rotateQuad(spun);
      }
      for (int i = 0; i < 4; i++) {
        expect((q[i] - spun[i]).distance, lessThan(.00001));
      }
    },
  );

  testWidgets(
    'mobile controls, independent launcher color and UI color, font and document picker',
    (tester) async {
      tester.view.physicalSize = const Size(360, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      String alias = 'graphite';
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(bridge, (call) async {
        switch (call.method) {
          case 'settings':
            return {
              'icon': alias,
              'font': 'IBM',
              'size': 100,
              'options': '{}',
              'secure': true,
              'lock': false,
              'english': false,
            };
          case 'documents':
            return {'docs': [], 'archive': []};
          case 'icon':
            alias = call.arguments['icon'];
            return alias;
          case 'preferences':
            return null;
          default:
            throw StateError(call.method);
        }
      });
      await app.init();
      await tester.pumpWidget(const Mustamsakati());
      await tester.pumpAndSettle();
      expect(find.text('طباعة'), findsNothing);
      expect(find.text('تجربة النماذج'), findsOneWidget);
      expect(find.text('المعرض'), findsOneWidget);
      expect(app.icon, 'graphite');
      for (final (name, accent) in [('عصري', 2), ('فاخر', 4), ('احترافي', 0)]) {
        await tester.tap(find.text('التصميم'));
        await tester.pumpAndSettle();
        await tester.tap(find.text(name));
        await tester.pumpAndSettle();
        expect(app.accent, accent);
        final hero = tester.widgetList<Image>(
          find.descendant(
            of: find.byType(ScanHero),
            matching: find.byType(Image),
          ),
        );
        expect(
          hero.any(
            (i) =>
                i.image is AssetImage &&
                (i.image as AssetImage).assetName ==
                    'assets/studio/card$accent.webp',
          ),
          isTrue,
        );
      }
      expect(find.byKey(const ValueKey('printer-graphite')), findsOneWidget);
      await tester.tap(find.byTooltip('القائمة'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('المظهر ونوع الخط'));
      await tester.pumpAndSettle();
      for (final color in iconNames) {
        expect(find.byKey(ValueKey('icon-$color')), findsOneWidget);
        expect(
          find.descendant(
            of: find.byKey(ValueKey('icon-$color')),
            matching: find.byKey(ValueKey('printer-$color')),
          ),
          findsOneWidget,
        );
      }
      final swatch = find.byKey(const ValueKey('icon-violet'));
      await tester.ensureVisible(swatch);
      await tester.pumpAndSettle();
      await tester.tap(swatch);
      await tester.pumpAndSettle();
      expect(alias, 'graphite');
      final button = find.byKey(const Key('apply-icon'));
      await tester.ensureVisible(button);
      await tester.pumpAndSettle();
      await tester.tap(button);
      await tester.pumpAndSettle();
      expect(alias, 'violet');
      expect(app.icon, 'violet');
      expect(app.design, 1);
      expect(app.accent, 0);
      expect(find.byKey(const ValueKey('printer-violet')), findsOneWidget);
      await app.init();
      await tester.pumpAndSettle();
      expect(app.icon, 'violet');
      app.scale = 125;
      app.refresh();
      tester.view.physicalSize = const Size(320, 650);
      await tester.pumpAndSettle();
      await tester.tap(find.text('المعرض'));
      await tester.pumpAndSettle();
      expect(find.text('البطاقة الوطنية'), findsOneWidget);
      expect(find.text('مستند رسمي'), findsOneWidget);
      expect(tester.takeException(), isNull);
    },
  );
}
