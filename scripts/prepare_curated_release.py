"""从固定来源和真实 Metal 回读图制作 Shader 正式发行候选；本脚本不发布。"""
from pathlib import Path
import argparse, hashlib, json, re, shutil, subprocess, tomllib
from PIL import Image, ImageDraw, ImageFont, ImageOps

ROOT=Path(__file__).resolve().parents[1]
# 所有本机工作目录和工具入口由命令参数提供，不进入公开包。
FONT='/System/Library/Fonts/STHeiti Medium.ttc'
Q=lambda v:json.dumps(v,ensure_ascii=False)
SHA=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
FONT_LOAD=lambda n:ImageFont.truetype(FONT,n)
BG='#EEE9DE';INK='#29282A';MUTED='#625D58'


def command(*argv):
 result=subprocess.run(list(map(str,argv)),cwd=ROOT,capture_output=True,text=True)
 if result.returncode:raise RuntimeError(result.stderr+result.stdout)
 return json.loads(result.stdout)


def caption(draw,xy,text,size=28,fill=INK,max_width=None):
 font=FONT_LOAD(size)
 while max_width and draw.textbbox((0,0),text,font=font)[2]>max_width:
  size-=1;font=FONT_LOAD(size)
 draw.text(xy,text,font=font,fill=fill)


def contained(canvas,img,box,resample):
 x,y,w,h=box;tile=ImageOps.contain(img,(w,h),resample)
 canvas.paste(tile,(x+(w-tile.width)//2,y+(h-tile.height)//2))


def media(family,title,en,record,out):
 out.mkdir(parents=True,exist_ok=True)
 original=Image.open(WORK/'input.png').convert('RGB')
 effect=Image.open(record['output']).convert('RGB')
 if SHA(WORK/'input.png')!=render_report['input_sha256'] or SHA(record['output'])!=record['sha256']:
  raise ValueError('渲染输入或输出摘要不匹配：'+family)
 shutil.copyfile(WORK/'input.png',out/'input.png')
 shutil.copyfile(record['output'],out/'render.png')
 cover=Image.new('RGB',(1600,800),BG);d=ImageDraw.Draw(cover)
 caption(d,(42,24),title,40,max_width=1480)
 caption(d,(44,79),en,22,MUTED,max_width=1450)
 for i,(name,img,resample) in enumerate([('原图',original,Image.Resampling.NEAREST),('Metal 实际输出',effect,Image.Resampling.LANCZOS)]):
  contained(cover,img,(40+i*800,145,720,540),resample)
  caption(d,(44+i*800,725),name,27)
 cover.save(out/'cover.webp',quality=94)
 for key,name,img,resample in [('original','原始输入',original,Image.Resampling.NEAREST),('effect','Metal 实际输出',effect,Image.Resampling.LANCZOS)]:
  shot=Image.new('RGB',(1600,900),BG);draw=ImageDraw.Draw(shot)
  caption(draw,(44,25),title+' · '+name,36,max_width=1500)
  contained(shot,img,(80,105,1440,720),resample)
  caption(draw,(44,845),'同一测试图样 · '+record['variant'],23,MUTED,max_width=1500)
  shot.save(out/(key+'.png'))
 comparison=Image.new('RGB',(1600,900),BG);comparison.paste(cover,(0,50));comparison.save(out/'comparison.png')
 icon=Image.new('RGB',(512,512),BG)
 contained(icon,effect,(32,32,448,448),Image.Resampling.LANCZOS)
 icon.save(out/'icon.png')
 label=Image.new('RGB',(1024,908),BG);draw=ImageDraw.Draw(label)
 caption(draw,(48,30),'CONTINUE / SHADER',26,MUTED)
 caption(draw,(48,88),title,46,max_width=928)
 contained(label,effect,(48,175,928,620),Image.Resampling.LANCZOS)
 caption(draw,(48,839),en,26,INK,max_width=928)
 label.save(out/'label.webp',quality=94)
 origin={'renderer':render_report['renderer'],'family':family,'variant':record['variant'],'preset':record['preset'],'input_sha256':SHA(WORK/'input.png'),'render_sha256':record['sha256'],'composition':'Original and real GPU readback are resized and framed; shader pixels are not simulated or painted.','files':{p.name:SHA(p) for p in out.iterdir() if p.is_file() and p.name!='media-origin.json'}}
 (out/'media-origin.json').write_text(json.dumps(origin,ensure_ascii=False,indent=2)+'\n')
 return origin


def source_closure(source, entrypoints):
 """仅遍历入选预设的实际依赖；原始冻结文件不改写。"""
 pending=list(entrypoints);seen=set()
 while pending:
  name=pending.pop();path=(source/name).resolve();name=str(path.relative_to(source))
  if name in seen:continue
  seen.add(name)
  if path.suffix.lower() not in ['.slangp','.slang','.h','.hlsl','.inc','.glsl']:continue
  text=re.sub(r'/\*.*?\*/','',path.read_bytes().decode('utf-8',errors='replace'),flags=re.S)
  refs=[]
  if path.suffix=='.slangp':
   pairs=[];textures=[]
   for line in text.splitlines():
    line=line.strip()
    if line.startswith('#reference '):refs.append(line.split(None,1)[1].strip('"'))
    elif '=' in line and not line.startswith(('#','//')):
     key,value=line.split('=',1);key=key.strip();value=value.split('//',1)[0].strip().strip('"');pairs.append((key,value))
     if key=='textures':textures=value.split(';')
   refs += [v for k,v in pairs if re.fullmatch(r'shader\d+',k) or k in textures]
  else:
   text=re.sub(r'//[^\n]*','',text)
   refs += re.findall(r'^\s*#(?:include|pragma include)\s+"([^"]+)"',text,re.M)
  pending += [str(path.parent/r) for r in refs]
 return seen


def restrict_variants(source, registry, variants):
 selected={v['id'] for v in variants}
 ui=json.loads((source/'ui.json').read_text())
 ui['variants']={k:v for k,v in ui['variants'].items() if k in selected}
 expected=set()
 for path in (source/'parameters').glob('*.json'):
  if path.stem=='family':continue
  if path.stem not in selected:path.unlink()
  else:expected.update(p['id'] for p in json.loads(path.read_text())['parameters'])
 ui['parameters']={k:v for k,v in ui['parameters'].items() if k in expected}
 (source/'ui.json').write_text(json.dumps(ui,ensure_ascii=False,indent=2)+'\n')
 description=json.loads((source/'parameters/family.json').read_text())
 for id in list(description['parameters']):
  item=description['parameters'][id]
  item['variants']={k:v for k,v in item['variants'].items() if k in selected}
  if not item['variants']:del description['parameters'][id];continue
  values=list(item['variants'].values())
  item['differing_fields']=[key for key in item['differing_fields'] if any(v[key]!=values[0][key] for v in values[1:])]
 (source/'parameters/family.json').write_text(json.dumps(description,ensure_ascii=False,indent=2)+'\n')
 closure=source_closure(source,[v['entrypoint'] for v in variants])
 for file in registry['files']:
  if file['path'] not in closure:(source/file['path']).unlink()
 return closure


def prepare(family,registry,record,args):
 generated=args.candidate_root or args.out/'generated'
 if args.candidate_root:
  report=generated/(family+'-report.json')
  build=json.loads(report.read_text())
 else:
  build=command(GENERATOR,'build','--family',family,'--out',generated)
 source=args.out/'sources'/family
 source.parent.mkdir(parents=True,exist_ok=True)
 shutil.copytree(generated/family,source)
 cart=tomllib.loads((source/'cartfile.toml').read_text())
 approval=approvals.get(family,{})
 variants=registry['variants']
 if family=='sony-megatron':variants=[v for v in variants if v['id']=='sdr']
 if 'variants' in approval:variants=[v for v in variants if v['id'] in approval['variants']]
 if not variants:raise ValueError('变体白名单为空：'+family)
 closure=restrict_variants(source,registry,variants)
 replacements={}
 replacement_map=json.loads(args.replacement_json.read_text()) if args.replacement_json else {}
 if args.stock_replacement:replacement_map['stock.slang']=str(args.stock_replacement)
 for target,new_source in replacement_map.items():
  if (source/target).exists():
   path=Path(new_source);path=path if path.is_absolute() else ROOT/path
   original_sha=SHA(source/target);shutil.copyfile(path,source/target)
   replacements[target]={'origin':'Continue original implementation','license':'MIT','sha256':SHA(source/target),'replaced_upstream_sha256':original_sha}
 if replacements:
  shutil.copyfile(args.stock_license,source/'LICENSES/continue-shader-MIT.txt')
  closure=source_closure(source,[v['entrypoint'] for v in variants])
 for target in approval.get('exclude_files',[]):
  (source/target).unlink()
 for extra in approval.get('license_files',[]):
  path=Path(extra['source']);path=path if path.is_absolute() else ROOT/path
  destination=source/extra['destination'];destination.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(path,destination)
 metadata=json.loads((ROOT/registry['packaging']['metadata_file']['path']).read_text())
 name=metadata['name'];summary=metadata['summary'];tags=metadata['tags']
 if family=='sony-megatron':
  name={'zh-CN':'Megatron 显像管','en':'Megatron CRT'}
  summary={'zh-CN':'为普通显示器提供 Megatron SDR 显像管效果，可调整扫描线、色彩与亮度。','en':'Applies the Megatron CRT effect in SDR, with adjustable scanlines, color, and brightness.'}
 if family=='anti-aliasing' and [v['id'] for v in variants]==['smaa']:
  name={'zh-CN':'SMAA 边缘平滑','en':'SMAA'}
  summary={'zh-CN':'通过边缘识别和多阶段混合，平滑三维游戏画面中的锯齿。','en':'Smooths jagged edges in 3D game images using edge detection and multi-pass blending.'}
 title=name.get('zh-CN',name['en']);en=name['en']
 if replacements:
  if not args.renderer:raise ValueError('自有stock替换后的正式媒体必须经--renderer实际重渲染')
  output=args.out/'renders'/f'{family}-{variants[0]["id"]}.png';output.parent.mkdir(exist_ok=True)
  result=subprocess.run([str(args.renderer),str(source/variants[0]['entrypoint']),str(WORK/'input.png'),str(output)],capture_output=True,text=True)
  if result.returncode:raise RuntimeError(result.stderr)
  record=dict(record,output=str(output),sha256=SHA(output),preset=variants[0]['entrypoint'],variant=variants[0]['id'])
 media_dir=args.media_root/args.version/family
 origin=media(family,title,en,record,media_dir)
 shutil.copytree(media_dir,source/'presentation')
 resource=tomllib.loads((source/'continue.toml').read_text())
 lines=['schema = "continue.resource.v1"','type = "shader"','id = '+Q(resource['id']),'name = '+Q(en),'version = '+Q(args.version),'author = '+Q(resource['author']),'license = '+Q(approval.get('license',resource['license'])),'description = '+Q(summary['zh-CN']),'entrypoint = '+Q(variants[0]['entrypoint']),'','[[targets]]','runtime = "continue"','','[shader]','format = "slang"','ui = "ui.json"']
 for v in variants:lines+=['',f'[shader.variants.{v["id"]}]','entrypoint = '+Q(v['entrypoint']),'parameters = '+Q('parameters/'+v['id']+'.json')]
 (source/'continue.toml').write_text('\n'.join(lines)+'\n')
 if family=='sony-megatron':
  ui=json.loads((source/'ui.json').read_text());ui['label']=name;ui['description']=summary
  (source/'ui.json').write_text(json.dumps(ui,ensure_ascii=False,indent=2)+'\n')
  readme='# Megatron 显像管\n\n'+summary['zh-CN']+'\n\n## 安装与使用\n\n安装后手动选择本 Shader。此版本只提供 SDR 效果，不会启用 HDR 输出。安装不会替换当前游戏的画面设置。\n\n## 使用条件\n\n可调节扫描线、荧光掩膜、亮度与色彩。HDR 入口仍在后续验收范围内，需要宿主、显示器和完整输出链路支持后再提供。\n'
 else:readme=(ROOT/'docs/carts'/f'{family}.md').read_text()
 if family=='anti-aliasing' and [v['id'] for v in variants]==['smaa']:
  readme='# SMAA 边缘平滑\n\n'+summary['zh-CN']+'\n\n安装后手动选择本 Shader。可调节边缘识别阈值、搜索范围和拐角圆滑程度。它处理最终图像，文字和像素画可能变软。\n'
 if family.startswith('crt-') or family in ['scanline-fract','nearest']:
  variant_labels={'standard':'标准','tate':'竖屏','fast':'轻量','hd':'高清','ntsc':'复合视频','nearest':'原样像素'}
  choices='、'.join(variant_labels.get(v['id'],v['id']) for v in variants)
  readme=f'# {title}\n\n{summary["zh-CN"]}\n\n## 安装与使用\n\n安装后手动选择本 Shader。安装不会替换当前游戏的画面设置。\n\n## 包含的效果\n\n提供{choices}效果。'
  if family.startswith('crt-') or family=='scanline-fract':readme+='可从低分辨率像素游戏开始比较，再按显示器调整亮度与扫描线观感。'
  if family=='crt-geom':readme+='竖屏变体用于纵向显示的街机画面。'
  if family in ['crt-guest-advanced','crt-royale']:readme+='多个处理阶段会增加 GPU 负担，轻量变体的实际性能也应按设备比较。'
  if family=='nearest':readme+='不提供参数调节，适合希望保留原始像素的整数倍缩放。'
  readme+='\n\n逐款游戏、动态画面、性能和跨平台表现仍待验收。\n'
 readme=readme.replace('当前为预览版本，逐款游戏的动态画面、性能和跨平台表现仍待验收。','逐款游戏的动态画面、性能和跨平台表现仍待验收。')
 readme+='\n## 展示画面\n\n展示图使用同一测试图样，经 macOS Metal 实际渲染后回读。它用于比较画面变化，不代表每款游戏、动态效果、性能或其他平台均已验收。\n'
 (source/'README.md').write_text(readme)
 appearance={'shell_resource':'org.continue.content.cart-shells','shell_model':'CONTINUE-CART-013','shell':['#73B8A5','#86A8CB','#B6A871'][int(hashlib.sha256(family.encode()).hexdigest()[:2],16)%3],'inscription':'official-keep-playing'}
 screenshots=['presentation/original.png','presentation/effect.png','presentation/comparison.png']
 include=list(dict.fromkeys([p for p in cart['include']['paths'] if (source/p.rstrip('/')).exists()]+['presentation/','RELEASE_NOTES.md','release-origin.json']))
 manifest=['schema = "continue.cartfile.v2"','id = '+Q(cart['id']),'default_locale = "zh-CN"','version = '+Q(args.version),'author = '+Q(cart['author']),'publisher = "Continue"','description = '+Q(summary['zh-CN']),'tags = '+Q(tags),'','[name]']
 for key,val in name.items():manifest += [Q(key)+' = '+Q(val)]
 manifest+=['','[summary]']
 for key,val in summary.items():manifest += [Q(key)+' = '+Q(val)]
 manifest+=['','[presentation]','icon = "presentation/icon.png"','cover = "presentation/cover.webp"','label = "presentation/label.webp"','screenshots = '+Q(screenshots)]
 for key,val in appearance.items():manifest += [key+' = '+Q(val)]
 manifest+=['','[links]','source = '+Q(registry['repository']),'','[artifact]','format = "cart.zip.v1"','','[artifact.target]','','[include]','paths = '+Q(include)]
 (source/'cartfile.toml').write_text('\n'.join(manifest)+'\n')
 if approval.get('credit_note'):
  (source/'CREDITS.md').write_text('# 署名与来源\n\n'+registry['copyright']+'\n\n'+approval['credit_note']+'\n\n固定来源：'+registry['repository']+' @ '+registry['commit']+'\n\n对应许可全文见 LICENSES/ 与源码原始声明。\n')
 if replacements:
  with (source/'CREDITS.md').open('a') as f:f.write('\nContinue 自行实现本包所用基础渲染文件，替换范围与摘要见 provenance.json。自有部分采用 MIT 许可，完整文本见 LICENSES/continue-shader-MIT.txt。\n')
 with (source/'CREDITS.md').open('a') as f:f.write('\n## 展示与卡带外观\n\nContinue 制作测试图样、真实 Metal 回读与排版；展示媒体不含游戏画面或第三方游戏素材。模型引用 '+appearance['shell_resource']+' / '+appearance['shell_model']+'，本包不重复携带 GLB。原始 Shader 与素材署名及许可继续保留。\n')
 release_notes=f'# {title} {args.version}\n\n- 首次正式发行配方，包含 '+ '、'.join(v['id'] for v in variants)+' 变体。\n- 新增同一输入的真实 Metal 效果对比、原图和效果截图。\n- 提供专用贴纸、图标与光谱卡带模型外观。\n- macOS Metal 静态渲染已核对；动态效果、性能与其他平台仍需逐项验收。\n'
 if family=='sony-megatron':release_notes+='- 当前只提供 SDR；HDR 入口继续保留在候选与总体待验收范围。\n'
 (source/'RELEASE_NOTES.md').write_text(release_notes)
 release_origin={'kind':'source-locked-shader-family-release','source_commit':registry['commit'],'source_candidate_version':registry['version'],'source_candidate_sha256':build['bundle_sha256'],'release_version':args.version,'render':origin,'variants':[v['id'] for v in variants],'excluded_variants':['hdr'] if family=='sony-megatron' else [],'excluded_reason':'Requires HDR host/output acceptance' if family=='sony-megatron' else None}
 (source/'release-origin.json').write_text(json.dumps(release_origin,ensure_ascii=False,indent=2)+'\n')
 provenance=json.loads((source/'provenance.json').read_text())
 provenance['packaging_release_version']=args.version
 provenance['validation']['gpu_render']=True
 provenance['validation']['gpu_render_scope']='Selected default preset; static Metal preview; no temporal, HDR, performance or cross-platform claim'
 provenance['source_files']=[dict(f,**({'origin':'Continue original implementation','license':'MIT','sha256':replacements[f['path']]['sha256'],'replaced_upstream_sha256':replacements[f['path']]['replaced_upstream_sha256']} if f['path'] in replacements else {'origin':registry['repository']+' @ '+registry['commit']})) for f in provenance['source_files'] if f['path'] in closure]
 if approval.get('license'):provenance['license']=approval['license']
 if approval.get('credit_note'):provenance['license_scope']=approval['credit_note']
 resource['license']=approval.get('license',resource['license'])
 provenance['files']={str(p.relative_to(source)):{'sha256':SHA(p),'size':p.stat().st_size} for p in sorted(source.rglob('*')) if p.is_file() and p.name!='provenance.json'}
 (source/'provenance.json').write_text(json.dumps(provenance,ensure_ascii=False,indent=2)+'\n')
 inspect=command(TOOL,'inspect',source)
 if args.prepare_only:
  return {'family':family,'cart_id':cart['id'],'resource_id':resource['id'],'version':args.version,'tag':family+'/v'+args.version,'source_tree':str(source),'variants':[v['id'] for v in variants],'media':str(media_dir),'appearance':appearance,'inspect':inspect,'render':origin,'license':resource['license'],'byte_size':None,'status':'prepared-awaiting-license-audit'}
 package=args.out/'carts'/f'{family}-{args.version}.cart';package.parent.mkdir(exist_ok=True)
 pack=command(TOOL,'pack',source,'--out',package)
 verify=command(TOOL,'verify',package)
 issues=[i for i in verify.get('issues',[]) if 'signature verification is not implemented' not in i]
 if issues:raise ValueError(issues)
 record={'family':family,'cart_id':cart['id'],'resource_id':resource['id'],'version':args.version,'tag':family+'/v'+args.version,'path':str(package),'source_tree':str(source),'sha256':SHA(package),'byte_size':package.stat().st_size,'source_commit':registry['commit'],'variants':[v['id'] for v in variants],'media':str(media_dir),'appearance':appearance,'inspect':inspect,'verify':verify,'render':origin,'license':resource['license']}
 (args.out/'reports').mkdir(exist_ok=True)
 (args.out/'reports'/f'{family}.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')
 return record


parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--out',type=Path,required=True)
parser.add_argument('--render-root',type=Path,required=True,help='包含input.png、render-report.json与renders/的验证目录')
parser.add_argument('--candidate-root',type=Path,help='可选，已有生成器展开树与*-report.json目录；省略则现场生成')
parser.add_argument('--cart-tool',type=Path,required=True,help='正式continue-cart CLI')
parser.add_argument('--generator',type=Path,default=ROOT/'target/debug/continue-shader-carts')
parser.add_argument('--media-root',type=Path,default=ROOT/'media/releases')
parser.add_argument('--approval-json',type=Path,help='核定家族、变体白名单、许可字段与随包材料')
parser.add_argument('--replacement-json',type=Path,help='{包内目标路径: 自有来源相对仓库路径}替换映射；仅替换本家族实际使用文件')
parser.add_argument('--stock-replacement',type=Path,help='Continue 自有通用pass源码；只替换使用stock.slang的源树')
parser.add_argument('--stock-license',type=Path,default=ROOT/'LICENSES/continue-shader-MIT.txt')
parser.add_argument('--renderer',type=Path,help='替换stock后实际重渲染默认入口的Metal工具')
parser.add_argument('--prepare-only',action='store_true',help='只准备并inspect源树；不创建最终Cart')
parser.add_argument('--version',default='0.1.0')
parser.add_argument('--families',nargs='*')
args=parser.parse_args();args.out=args.out.resolve()
WORK=args.render_root.resolve();TOOL=args.cart_tool.resolve();GENERATOR=args.generator.resolve();args.media_root=args.media_root.resolve()
if args.out.exists():raise ValueError('为防止覆盖候选，请使用新的输出目录：'+str(args.out))
args.out.mkdir(parents=True)
render_report=json.loads((WORK/'render-report.json').read_text())
approvals=json.loads(args.approval_json.read_text())['families'] if args.approval_json else {}
records=[];blocked=[]
for path in sorted((ROOT/'registry').glob('*.toml')):
 registry=tomllib.loads(path.read_text());family=registry['family']
 if args.approval_json and family not in approvals:continue
 if family in ['dot','sharp-bilinear','zfast-crt'] or (args.families and family not in args.families):continue
 if family=='motion-clarity':
  blocked.append({'family':family,'reason':'Requires real subframe presentation; no fabricated preview or inactive runtime feature is published.'});continue
 allowed=approvals.get(family,{}).get('variants')
 render=next((r for r in render_report['records'] if r['family']==family and r['status']=='passed' and (allowed is None or r['variant'] in allowed)),None)
 if render:render=dict(render,output=str(WORK/'renders'/Path(render['output']).name))
 if not render:blocked.append({'family':family,'reason':'No actual Metal render'});continue
 records.append(prepare(family,registry,render,args));print(family,records[-1]['byte_size'],flush=True)
summary={'schema':'continue.shader-release-preparation.v1','version':args.version,'carts':records,'blocked':blocked,'source_commit':'2b0530bac0e8083d9d643c194929dc0a6b69bd35','published':False}
(args.out/'release-manifest.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n')
contact=Image.new('RGB',(1600,((len(records)+3)//4)*200),BG)
for i,r in enumerate(records):
 img=Image.open(Path(r['media'])/'cover.webp');img.thumbnail((400,200));contact.paste(img,((i%4)*400,(i//4)*200))
contact.save(args.out/'contact-sheet.jpg',quality=94)
print('Prepared',len(records),'Blocked',len(blocked))
