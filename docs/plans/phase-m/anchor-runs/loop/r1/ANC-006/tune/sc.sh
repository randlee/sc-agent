# usage: sc.sh <tdir> <bundle>  -> filter + score with the shared qual/score.py, print per-case table vs oracle
W=/Users/randlee/github/sc-agent-worktrees/integrate/phase-m; d=$1; b=$2
python3 -c "
import json,sys
for l in open('$d/results.jsonl'):
  r=json.loads(l)
  if r['candidate_id']=='$b': print(json.dumps(r))" > $d/$b.jsonl
python3 $W/docs/plans/phase-m/anchor-runs/qual/score.py $d/$b.jsonl --out $d/score-$b.json > /dev/null
python3 -c "
import json
o={c['case_id']:c['expected_verdict'] for c in json.load(open('$d/oracle.frozen.json'))['cases']}
s=json.load(open('$d/score-$b.json'))
ok=0;low=1.0
rs={}
for l in open('$d/$b.jsonl'):
  r=json.loads(l); rs.setdefault(r['item_id'],[]).append({k:(v['choice'],v['confidence']) for k,v in r['answers'].items() if k in('relevant','addressed','contradicted')})
for c in s['cells']:
  e=o[c['item']]; v=c['verdict']; good=(v==e) or (e=='not_applicable' and v=='candidate_not_applicable'); ok+=good
  print('OK ' if good else 'BAD', c['item'], 'exp',e,'got',v, rs[c['item']])
print('cases right',ok,'of',len(s['cells']))
"
