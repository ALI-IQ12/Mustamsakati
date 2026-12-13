import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mustamsakati/main.dart';

void main() {
  testWidgets(
    'grey is immediately reachable on a phone and uses the grey pipeline',
    (tester) async {
      tester.view.physicalSize = const Size(360, 800);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      final bytes = base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
      );
      int? mode;
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(bridge, (call) async {
            if (call.method != 'process') throw StateError(call.method);
            mode = call.arguments['mode'];
            return {
              'before': bytes,
              'after': bytes,
              'ratio': 1.58,
              'samples': List.filled(9, bytes),
            };
          });
      await tester.pumpWidget(
        MaterialApp(
          home: Directionality(
            textDirection: TextDirection.rtl,
            child: Enhance({
              'source': 'test',
              'category': types.first,
              'title': 'Sample',
              'quad': flatten(fullQuad),
              'turns': 0,
              'index': -1,
            }),
          ),
        ),
      );
      await tester.pump(const Duration(milliseconds: 180));
      await tester.pumpAndSettle();
      expect(find.text('رمادي').hitTestable(), findsOneWidget);
      await tester.tap(find.text('رمادي'));
      await tester.pump(const Duration(milliseconds: 180));
      await tester.pumpAndSettle();
      expect(mode, 2);
      expect(tester.takeException(), isNull);
    },
  );
}
