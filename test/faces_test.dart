import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mustamsakati/main.dart';

void main() {
  testWidgets('front, back and add-back share both baselines across styles', (
    tester,
  ) async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(bridge, (call) async => []);
    for (final style in [0, 1, 2]) {
      for (final count in [1, 2]) {
        app.options = {'design': style};
        final doc = Doc({
          'id': 'sample',
          'title': types.first,
          'category': types.first,
          'pages': List.filled(count, '/sample.jpg'),
          'date': 1,
          'width': 85.6,
          'height': 53.98,
        });
        await tester.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: Center(
                child: SizedBox(width: 338, child: documentPanel(doc)),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        final a = tester.getRect(find.byKey(const ValueKey('face-sample-0')));
        final b = tester.getRect(find.byKey(const ValueKey('face-sample-1')));
        expect(a.top, b.top);
        expect(a.bottom, b.bottom);
        expect(a.width, b.width);
        expect(tester.takeException(), isNull);
      }
    }
  });
}
