import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mustamsakati/main.dart';

void main() {
  for (final source in ['camera', 'gallery']) {
    testWidgets('$source reaches cropping and keeps input until exit', (
      tester,
    ) async {
      tester.view.physicalSize = const Size(375, 854);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      const path = '/data/user/0/app/cache/capture/sample.jpg';
      const quad = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
      final events = <String>[];
      messenger.setMockMethodCallHandler(bridge, (call) async {
        events.add(call.method);
        switch (call.method) {
          case 'settings':
            return {
              'icon': 'graphite',
              'font': 'IBM',
              'size': 100,
              'options': '{}',
              'secure': true,
              'lock': false,
              'english': false,
            };
          case 'documents':
            return {'docs': [], 'archive': []};
          case 'camera':
          case 'gallery':
            return [path];
          case 'analyze':
            expect(call.arguments['source'], path);
            expect(call.arguments['camera'], source == 'camera');
            expect(call.arguments['index'], -1);
            return {
              'source': path,
              'width': 1,
              'height': 1,
              'image': base64Decode(
                'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
              ),
              'auto': quad,
              'alternate': quad,
              'uncertain': true,
            };
          case 'discard':
            expect(call.arguments['path'], path);
            return true;
          default:
            throw StateError(call.method);
        }
      });
      await app.init();
      await tester.pumpWidget(const Mustamsakati());
      await tester.pumpAndSettle();
      await tester.tap(find.text(source == 'camera' ? 'الكاميرا' : 'المعرض'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('البطاقة الوطنية'));
      await tester.pumpAndSettle();
      expect(find.byType(Editor), findsOneWidget);
      expect(find.text('قص ومعالجة'), findsOneWidget);
      expect(events, ['settings', 'documents', source, 'analyze']);
      nav.currentState!.pop();
      await tester.pumpAndSettle();
      expect(events.last, 'discard');
      expect(app.busy, false);
      expect(tester.takeException(), isNull);
    });
  }
}
