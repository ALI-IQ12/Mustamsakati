import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mustamsakati/main.dart';

void main() {
  test('grey retains tonal values separately from the two-tone profile', () {
    final filters = profiles(false);
    expect(filters.length, presetTitles.length);
    expect(presetTitles[5], 'رمادي');
    expect(filters[5].first, 2);
    expect(filters[6].first, 4);
    expect(tuning([6, 8, 5, 4]), [6, 8, 5, 4, 0, 0]);
    expect(filters.every((f) => f.length == 7), isTrue);
  });
  test(
    'normalized redaction coordinates and complete card bounds round trip',
    () {
      const masks = [Rect.fromLTRB(.04, .14, .24, .44)];
      expect(unpackMasks(packMasks(masks)), masks);
      expect(areaOf(fullQuad), 1);
      expect(sameBounds(fullQuad, decodeQuad(flatten(fullQuad)), .001), isTrue);
    },
  );
  test('sort and copy count do not change document selection', () {
    app.options = {};
    final d = Doc({
      'id': 'x',
      'title': 'Sample',
      'category': types.first,
      'date': 1,
      'pages': ['a', 'b'],
      'width': 85.6,
      'height': 53.98,
    });
    app.docs = [d];
    app.selected.add(d.id);
    expect(copies(d), 1);
    app.options['copies.x'] = 4;
    expect(copies(d), 4);
    expect(app.queue.single.id, 'x');
    app.options['copies.x'] = 35;
    expect(copies(d), 20);
  });
}
