"""Build the versioned relationship rules from supplied configuration tables."""
import argparse
import json
from collections import defaultdict
from pathlib import Path


ITEM_KEYS = {
    '兵书残卷': 'item:bingshucanjuan',
    '白金币': 'item:baijinbi',
    '阴符': 'item:yinfu',
    '阴符·异': 'item:yinfu_yi',
}


def convert(data_path, reference_levels_path, reference_limits_path):
    data = json.loads(data_path.read_text())
    reference_levels = json.loads(reference_levels_path.read_text())
    reference_limits = json.loads(reference_limits_path.read_text())
    levels = sorted(data['levels'], key=lambda row: row['level'])
    assert [row['level'] for row in levels] == list(range(1, 41)), 'Incomplete level table'
    assert [row['trust_value'] for row in levels] == list(range(100, 1001, 100)) + list(range(1200, 5001, 200)) + list(range(5500, 10001, 500))
    awards = lambda values: sorted((a['id'], a['amount']) for a in values)
    original = {row['level']: row for row in reference_levels['levels']}
    for row in levels:
        old = original[row['level']]
        assert (old['trust_value'], old['star_limit']) == (row['trust_value'], row['star_limit'])
        assert awards(row['awards']) == awards(old['awards'].values()), 'Awards differ from reference levels'
    limits = lambda rows: sorted((r['subject_id'], r['stage'], r['trust_exp_limit']) for r in rows)
    assert limits(reference_limits) == limits(data['breakthrough']), 'Breakthrough table differs from reference limits'
    assert len(set((r['subject_id'], r['stage']) for r in reference_limits)) == len(reference_limits)
    subjects = defaultdict(list)
    for row in data['breakthrough']:
        subjects[row['subject_id']].append(row)
    assert len(subjects) == 124
    result = {
        'version': 'relationships-2026-10-22-trust-v1',
        'source': '站内已核对信赖规则',
        'verified_on': '2026-10-22',
        'milestones': [
            {'at': r['trust_value'], 'rewards': [
                {'item_key': ITEM_KEYS[a['name']], 'name': a['name'], 'quantity': a['amount']}
                for a in r['awards']
            ]} for r in levels
        ],
        'subjects': [],
    }
    for _, rows in sorted(subjects.items()):
        assert len({r['subject_name'] for r in rows}) == 1
        cap = max(r['trust_exp_limit'] for r in rows)
        assert cap in (2000, 10000)
        result['subjects'].append({'name': rows[0]['subject_name'], 'max': cap})
    assert len({r['name'] for r in result['subjects']}) == len(subjects)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--data', type=Path, required=True)
    parser.add_argument('--reference-levels', type=Path, required=True)
    parser.add_argument('--reference-limits', type=Path, required=True)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    output = convert(args.data, args.reference_levels, args.reference_limits)
    args.output.write_text(json.dumps(output, ensure_ascii=False, indent=2) + '\n')
    print(f"Wrote {len(output['subjects'])} subjects and {len(output['milestones'])} reward levels to {args.output}")
