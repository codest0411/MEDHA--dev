"""Run with python contracts/check.py after installing jsonschema 4.x."""
from pathlib import Path
from json import loads
from jsonschema import Draft202012Validator as Validator
schema = loads(Path(__file__).with_name('intent.schema.json').read_text())
Validator.check_schema(schema)
v = Validator(schema)
note = dict(kind='write_note',root='desktop',name='Life.txt',mode='generate',input='life')
good = [note,dict(note,mode='literal'),dict(kind='open_note',reference='it'),
        dict(kind='inspect_screen',scope='display',question='Explain this'),
        dict(kind='invoke_control',label='Save'),dict(kind='clarify',question='Which file?'),
        dict(kind='unsupported',reason='Outside scope'),dict(kind='cancel')]
bad = [dict(note,name=n) for n in ['../Life.txt','x.exe','x:y.txt','a\\b.txt']]
bad += [dict(note,approved=True),dict(note,input=' '),dict(note,root='system'),
        dict(kind='shell'),dict(kind='cancel',payload='x'),{}]
for expected, cases in [(True,good),(False,bad)]:
    for case in cases:
        if v.is_valid(case) != expected:
            raise ValueError(case)
print(len(good)+len(bad),'schema checks passed. Native policy checks are separate.')
