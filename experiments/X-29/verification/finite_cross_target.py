#!/usr/bin/env python3
"""Describe factual versus fresh-population base cases on matched parent SCMs."""
import collections,hashlib,json,sys
from pathlib import Path
assert len(sys.argv)==3;raw=Path(sys.argv[1]).read_bytes();assert hashlib.sha256(raw).hexdigest()==sys.argv[2];truth=json.loads(Path('/data/violet/x29-runs/custody/finite-scm-v1/private.json').read_bytes())['truth'];pred={}
for line in raw.splitlines():
 x=json.loads(line);assert x['id'] in truth and x['id'] not in pred;pred[x['id']]=x
pairs=collections.defaultdict(dict)
for ident,t in truth.items():
 if t['rung']!='3' or t['variant']!='base':continue
 k=(t['graph'],t['root']);assert t['estimand'] not in pairs[k];pairs[k][t['estimand']]=(t['answer'],pred.get(ident,{}))
assert len(pairs)==20 and all(set(x)=={'factual','population'} for x in pairs.values());diff=[x for x in pairs.values() if x['factual'][0]!=x['population'][0]];out={}
for arm in ('causal','association','prior'):
 out[arm]={'eligible':len(diff),'both_correct':sum(all(row.get(arm)==gold for gold,row in pair.values()) for pair in diff)}
print(json.dumps({'parent_roots':len(pairs),'different_label_parents':len(diff),'paired_base_results':out,'scope':'finite synthetic same parent and visibly stated factual assignment; dependent roots; descriptive only'},sort_keys=True))
