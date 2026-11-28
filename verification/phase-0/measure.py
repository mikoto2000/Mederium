"""Reproducible synthetic Japanese context sizes, not tokenizer or LLM quality."""
import json
from pathlib import Path
world='人々が静かな図書室で交流する。'*100
place='窓際の机と本棚がある。'*100
soul='読書と星の観察が好き。好奇心が強い。'*200
history='今日はどんな本を読みましたか。'*100
summary='互いの趣味と約束を覚えている。'*100
rows=[]
for count in (3,20):
    # Other agents contribute public names only; never concatenate their SOULs.
    text=world+place+soul+''.join(f'参加者{i} ' for i in range(count))+history+summary
    rows.append({'participants':count,'world_bytes':len(world.encode()),'place_bytes':len(place.encode()),
                 'self_soul_bytes':len(soul.encode()),'100_turns_bytes':len(history.encode()),
                 'summary_bytes':len(summary.encode()),'prompt_utf8_bytes':len(text.encode()),
                 'tokenizer':'NOT-TESTED','context_8192_with_output_1024_byte_estimate_fits':len(text.encode())+1024<=8192})
root=Path(__file__).resolve().parents[2]
sample_world=(root/'examples/worlds/default/WORLD.md').read_text(encoding='utf-8')
sample_place=(root/'examples/worlds/default/places/lounge/PLACE.md').read_text(encoding='utf-8')
for name in ('alice','luna','shion'):
    sample_soul=(root/f'examples/agents/{name}/SOUL.md').read_text(encoding='utf-8')
    prompt=sample_world+sample_place+sample_soul+'alice luna shion'+history+summary
    rows.append({'fixture':'repository-sample-plus-synthetic-100-turns','self':name,'participants':3,
                 'world_bytes':len(sample_world.encode()),'place_bytes':len(sample_place.encode()),
                 'self_soul_bytes':len(sample_soul.encode()),'100_turns_bytes':len(history.encode()),
                 'summary_bytes':len(summary.encode()),'prompt_utf8_bytes':len(prompt.encode()),'tokenizer':'NOT-TESTED'})
print(json.dumps(rows,ensure_ascii=False,indent=2))
