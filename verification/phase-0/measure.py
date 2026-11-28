"""Reproducible synthetic Japanese context sizes, not tokenizer or LLM quality."""
import json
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
print(json.dumps(rows,ensure_ascii=False,indent=2))
