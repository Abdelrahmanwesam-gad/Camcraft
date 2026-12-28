import re,sys,os
R=(sys.argv[1] if len(sys.argv)>1 else os.path.dirname(os.path.abspath(__file__))+"/out")+"/"
# (event, case, red step names)
rows=[
('#7605','t53',['debug build: app']),('#7605','p7381',['debug build: app']),
('#7610','p7381',['app suites: rotary_leave_review']),
('#7619','p7504',['app suites: document_copy']),('#7619','p7371',['app suites: document_copy']),
('#7684','p7319',['app suites: coolant_air']),
('#7720','p7521',['app suites: machine']),
('#7755','p7554',['app suites: through_drill_counterbore']),
('#7844','t57',['ui suites: lib','xtask']),
('#7866','p7716',['debug build: app']),('#7866','p7744',['debug build: app']),
('#7866','p7204',['post suites: script_cycles']),('#7866','p7686',['post suites: script_cycles']),
('#7876','p7397',['app suites: rotary_leave_review']),
('#7914','p7661',['clippy','xtask']),('#7914','p7615',['clippy','xtask']),('#7914','p7502',['clippy','xtask']),
('#8393','p8385',['ui suites: lib']),
('#8422','p8233',['ui suites: lib']),('#8422','t84',['ui suites: lib']),
('#8452','p8284',['cl suites: origin_approach']),
('#8466','p8158',['app suites: stock_material_in_force']),
('#8481','p8026',['sim suites: lib']),('#8481','p8297',['sim suites: lib']),('#8481','t91',['sim suites: lib']),('#8481','t92',['sim suites: lib']),
('#8626','p8475',['app suites: carried_vise_seat']),('#8626','p8513',['app suites: carried_vise_seat']),
('#8868','p8785',['motion suites: lib']),
('#8897','p8726',['app suites: '+x for x in 'first_traverse first_traverse_table fixture_turn fixtures rotary_subplate rotary_subplate_standing'.split()]+['ui suites: lib']),
('#8956','p8872',['app suites: mcp_render']),
('#9186','p9054',['app suites: document_copy','app suites: stock_material_in_force']),
('#9509','p9032',['ui suites: lib']),('#9509','t139',['ui suites: lib']),
('#9554','p9458',['app suites: lib','app suites: drill_prior']),
]

# test module of a red UI lib test, for the step that runs named readers only
UI={'#8393':'donate','#8422':'v2_mark','#8897':'live_checks','#9509':'every_tool_of_the_door','#7844':'setup_picks_disarm'}
LINE=re.compile(r'  ok +0s  (.*?) +dry run$')
def read(c,k):
  f=R+c+'.'+k
  if not os.path.exists(f): return None
  t=open(f,errors='replace').read()
  return t,[m.group(1) for l in t.splitlines() if (m:=LINE.match(l))]
def lints(t,p): return any(re.search(r'cargo clippy .*(-p camcraft-%s |--workspace)'%p,l) or re.search(r'cargo clippy .*-p %s '%p,l) for l in t.splitlines())
def verdict(ev,c,k,s):
  r=read(c,k)
  if r is None: return '?'
  t,names=r; n=len(names)
  if s=='debug build: app': hit=lints(t,'app') or any(x.startswith('debug build: app') for x in names)
  elif s=='clippy': hit=lints(t,'xtask')
  elif s=='xtask': hit=lints(t,'xtask') or any(x.startswith(('xtask unit','xtask gate map')) for x in names)
  else: hit=s in names
  w='YES' if hit else 'no'
  if not hit and s=='ui suites: lib':
    step=[l for l in t.splitlines() if 'cargo test' in l and '-p camcraft-ui' in l and UI.get(ev,'~') in l]
    if step: w='YES (reader)'
    elif 'UI lib suite left' in t: w='left'
  if not hit and re.search(r'NOT RUN.*\b%s\b'%re.escape(s.replace(' suites: ',':')),t): w='left'
  return '%s /%d'%(w,n)
if __name__=='__main__':
  for ev,c,steps in rows:
    for s in steps: print(ev,c,s,*[verdict(ev,c,k,s) for k in('old','new','wide')],sep=' | ')
