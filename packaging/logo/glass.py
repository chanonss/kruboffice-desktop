"""Render a KrubOffice app logo with the Thai character as real 3D glass (Blender Cycles).
usage: SHAPE=bold python glass.py <app> renders/<app>-1024.png 1024 64 gold   (about 2 minutes on 4 cores)
Needs Python 3.13 and: pip install bpy pillow scikit-image scipy
import bpy, sys, re, math, os
from mathutils import Vector, Matrix
app,out,size,spp=sys.argv[1],os.path.abspath(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4])
variant=sys.argv[5] if len(sys.argv)>5 else 'gold'
here=os.path.dirname(os.path.abspath(__file__))
BG={'khiankrub':('#4478c1','#1e3a8a'),'khitkrub':('#39a58d','#0f6e56'),'phutkrub':('#d47a57','#9a3a1f'),'kaekrub':('#ee5a44','#b3261b')}[app]
SHAPE=os.environ.get('SHAPE','round')   # round | bold (outline grown) | flat (flat face, narrow polished edge)
WHITE=variant=='white'                    # white tile, glass in the app colour
def lin(h):
    c=[int(h[i:i+2],16)/255 for i in (1,3,5)]
    return tuple(x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in c)+(1,)
bpy.ops.wm.read_factory_settings(use_empty=True)
S=bpy.context.scene
U=1/100  # svg px -> scene units, origin = tile centre
def P(x,y): return ((x-256)*U,(256-y)*U)

# ---- outline -> filled, extruded, rounded curve
svg=open(f'{here}/outlines/{app}.svg').read()
g=svg[svg.index('<g '):]
d=re.search(r'<path[^>]* d="([^"]+)"',g).group(1) if app!='kaekrub' else re.search(r' d="(M66[^"]+)"',g).group(1)
if app=='kaekrub': xf=lambda x,y:(108.58+.52*x,407.72-.52*y)
elif app=='khiankrub': xf=lambda x,y:(x-11,y-7)
else: xf=lambda x,y:(x,y)
tok=re.findall(r'[MLQHVZ]|-?\d+\.?\d*',d); i=0; cur=None; cmd=None; subs=[]
def num():
    global i; v=float(tok[i]); i+=1; return v
while i<len(tok):
    if tok[i].isalpha(): cmd=tok[i]; i+=1
    if cmd=='Z': continue
    if cmd=='M': cur=(num(),num()); subs.append([(None,None,cur)]); cmd='L'; continue
    if cmd=='L': n=(num(),num()); subs[-1].append(('L',None,n))
    elif cmd=='H': n=(num(),cur[1]); subs[-1].append(('L',None,n))
    elif cmd=='V': n=(cur[0],num()); subs[-1].append(('L',None,n))
    elif cmd=='Q': c=(num(),num()); n=(num(),num()); subs[-1].append(('Q',c,n))
    cur=n
def flat(sub):
    pts=[]; p=sub[0][2]; pts.append(p)
    for k,c,n in sub[1:]:
        if k=='L': pts.append(n)
        else:
            for t in range(1,15):
                t/=14; pts.append(tuple((1-t)**2*p[a]+2*t*(1-t)*c[a]+t*t*n[a] for a in (0,1)))
        p=n
    o=[]
    for q in pts:
        if not o or math.dist(o[-1],q)>.3: o.append(q)
    if math.dist(o[0],o[-1])<.3: o.pop()
    return [xf(*q) for q in o]
def roundc(pts,r):
    "round sharp corners so the glass has poured, not cut, corners"
    n=len(pts); o=[]
    for k in range(n):
        a,b,c=(Vector(pts[(k+j)%n]) for j in (-1,0,1)); u,v=a-b,c-b
        ang=u.angle(v)
        if ang>math.radians(150): o.append(tuple(b)); continue
        l=min(r/math.tan(ang/2) if ang>1 else r, u.length*.45, v.length*.45)
        s,e=b+u.normalized()*l,b+v.normalized()*l
        for t in range(9):
            t/=8; o.append(tuple((1-t)**2*s+2*t*(1-t)*b+t*t*e))
    return o
import numpy as np
from PIL import Image, ImageDraw
from skimage import measure
from scipy import ndimage as nd
# height field: rounded pillow profile from the distance to the outline
R=4; N=512*R//2; k=N/512
im=Image.new('L',(N*2,N*2),0); dr=ImageDraw.Draw(im)
for j,s in enumerate(subs):
    dr.polygon([(x*k*2,y*k*2) for x,y in roundc(flat(s),10 if j==0 else 0)],fill=255 if j==0 else 0)
m=np.asarray(im.resize((N,N),Image.LANCZOS))/255.
sd=(nd.distance_transform_edt(m>.5)-nd.distance_transform_edt(m<=.5))/k
sd=nd.gaussian_filter(sd,(1.2 if SHAPE=='flat' else 2.4)*k)            # px, + inside
# solid: voxel SDF, then marching cubes => watertight glass
H,B,ZS=(50.,13.,1.) if SHAPE=='flat' else (60.,29.,.80)
G=float(os.environ.get('GROW',{'round':0,'bold':7,'flat':1.5}[SHAPE]))
# grow the outline, but keep narrow gaps (the loops of kho khai / kho khwai) open by at least ~4.5 px each side
room=nd.zoom(nd.grey_dilation(np.maximum(-sd[::4,::4],0),footprint=np.hypot(*np.mgrid[-10:11,-10:11])<=10),4,order=1)
sd=sd+nd.gaussian_filter(np.clip(room-4.5,0,G),9*k)                                # thickness and edge radius in svg px
st=2; f=sd[::st,::st]; vox=st/k
z=np.arange(-H/2-3*vox,H/2+3*vox,vox)
dz=np.abs(z)-(H/2-B)
qx=B-f                                      # >0 near edge
v=np.sqrt(np.maximum(qx,0)[...,None]**2+np.maximum(dz,0)[None,None,:]**2)+np.minimum(np.maximum(qx[...,None],dz[None,None,:]),0)-B
v=nd.gaussian_filter(v.astype('f4'),1.9)
ve,fa,_,_=measure.marching_cubes(v,0,step_size=1)
xs=ve[:,1]*vox; ys=ve[:,0]*vox; zs=ve[:,2]*vox+z[0]
LIFT=float(os.environ.get('LIFT',14))       # gap between the tile and the glass
V=np.stack([(xs-256)*U,(256-ys)*U,((zs+H/2)*ZS+LIFT)*U],1)
me=bpy.data.meshes.new('glass'); me.from_pydata(V.tolist(),[],fa.tolist()); me.update()
ob=bpy.data.objects.new('glass',me); S.collection.objects.link(ob)
for p in me.polygons: p.use_smooth=True
sm=ob.modifiers.new('s','SMOOTH'); sm.iterations=40; sm.factor=.5
import bmesh; bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(me); bm.free()

# ---- materials
def mat(n):
    M=bpy.data.materials.new(n); M.use_nodes=True; return M,M.node_tree.nodes,M.node_tree.links
M,n,l=mat('glass'); b=n['Principled BSDF']
b.inputs['Base Color'].default_value=(1,1,1,1); b.inputs['Roughness'].default_value=.015
b.inputs['IOR'].default_value=1.5; b.inputs['Transmission Weight'].default_value=1
ab=n.new('ShaderNodeVolumeAbsorption')
col,den={'gold':((1,.78,.20,1),1.1),'light':((1,.84,.42,1),.8),'clear':((.93,.97,1,1),.35),'white':(tuple(max(x,.02)**.5 for x in lin(BG[0])[:3])+(1,),1.0)}[variant]
ab.inputs['Color'].default_value=col; ab.inputs['Density'].default_value=float(os.environ.get('DEN',den))
l.new(ab.outputs[0],n['Material Output'].inputs['Volume']); me.materials.append(M)

# tile: rounded square with the app gradient, softly bevelled
cu=bpy.data.curves.new('tile','CURVE'); cu.dimensions='2D'; cu.fill_mode='BOTH'
r=108; pts=[]
for cx,cy,a0 in ((396,116,-90),(396,396,0),(116,396,90),(116,116,180)):
    for t in range(25):
        a=math.radians(a0+t*90/24); pts.append(P(cx+r*math.cos(a),cy+r*math.sin(a)))
sp=cu.splines.new('POLY'); sp.points.add(len(pts)-1); sp.use_cyclic_u=True
for q,(x,y) in zip(sp.points,pts): q.co=(x,y,0,1)
cu.extrude=.10; cu.bevel_depth=.05; cu.bevel_resolution=6; cu.offset=-.05
t=bpy.data.objects.new('tile',cu); S.collection.objects.link(t); t.location.z=-.15
M,n,l=mat('tile'); b=n['Principled BSDF']; b.inputs['Roughness'].default_value=.42; b.inputs['Specular IOR Level'].default_value=.25
geo=n.new('ShaderNodeNewGeometry'); mp=n.new('ShaderNodeVectorMath'); mp.operation='DOT_PRODUCT'; mp.inputs[1].default_value=(.7/1.49,-1/1.49,0)
mr=n.new('ShaderNodeMapRange'); mr.inputs[1].default_value=-2.5; mr.inputs[2].default_value=2.5
rp=n.new('ShaderNodeValToRGB'); TC=('#ffffff','#e3e7ee') if WHITE else BG; rp.color_ramp.elements[0].color=lin(TC[0]); rp.color_ramp.elements[1].color=lin(TC[1])
l.new(geo.outputs['Position'],mp.inputs[0]); l.new(mp.outputs['Value'],mr.inputs[0]); l.new(mr.outputs[0],rp.inputs[0]); l.new(rp.outputs[0],b.inputs['Base Color'])
b.inputs['Emission Strength'].default_value=float(os.environ.get('EMI',.12)); l.new(rp.outputs[0],b.inputs['Emission Color'])
cu.materials.append(M)
APP={'khiankrub':(.022,.085,.46,1),'khitkrub':(.006,.23,.14,1),'phutkrub':(.60,.13,.018,1),'kaekrub':(.68,.022,.012,1)}[app]
# painted light on the tile: a soft diagonal sheen (bends where the glass refracts it) and the light the glass focuses into its own shadow
def img(name,a):
    I=bpy.data.images.new(name,a.shape[1],a.shape[0],float_buffer=True,is_data=True)
    q=np.ones(a.shape+(4,),'f4'); q[...,:3]=a[::-1,:,None]; I.pixels.foreach_set(q.ravel()); I.update()
    T=n.new('ShaderNodeTexImage'); T.image=I; T.extension='CLIP'; l.new(uv.outputs[0],T.inputs[0]); return T
uv=n.new('ShaderNodeVectorMath'); uv.operation='MULTIPLY_ADD'; uv.inputs[1].default_value=(1/5.12,1/5.12,0); uv.inputs[2].default_value=(.5,.5,0); l.new(geo.outputs['Position'],uv.inputs[0])
g=512; yy,xx=np.mgrid[0:g,0:g]; t=(xx+yy*1.25)
ss=lambda a,b,x: np.clip((x-a)/(b-a),0,1)**2*(3-2*np.clip((x-a)/(b-a),0,1))
band=ss(430,436,t)*(1-ss(560,566,t))+.7*ss(590,596,t)*(1-ss(622,628,t))
f5=nd.zoom(sd,512/N,order=1)[:g,:g]
ca=nd.gaussian_filter(ss(10,27,f5),5); ca=nd.shift(ca,(35,24),order=1)*(f5<60)
T1=img('band',band.astype('f4')); T2=img('caustic',ca.astype('f4'))
# light gathered by the glass: rays that come through it see a warmer, brighter tile (stands in for caustics)
GL={'gold':((1,.69,.09,1),.87,1.15),'light':((1,.80,.36,1),.5,1.1),'clear':((.90,.96,1,1),.30,1.0),'white':(APP,.80,1.15)}[variant]
lp=n.new('ShaderNodeLightPath'); em=n.new('ShaderNodeEmission'); em.inputs[1].default_value=GL[2]
def lean(nt,ln,vec,lo,hi):
    "brightness by the direction the refracted ray leans: towards the key light = bright, away = deep"
    dt=nt.new('ShaderNodeVectorMath'); dt.operation='DOT_PRODUCT'; dt.inputs[1].default_value=(-.62,.78,0); ln.new(vec,dt.inputs[0])
    m=nt.new('ShaderNodeMapRange'); m.interpolation_type='SMOOTHSTEP'; W_=.38 if SHAPE=='flat' else .75; m.inputs[1].default_value=-W_; m.inputs[2].default_value=W_; m.inputs[3].default_value=lo; m.inputs[4].default_value=hi
    ln.new(dt.outputs['Value'],m.inputs[0]); return m.outputs[0]
neg=n.new('ShaderNodeVectorMath'); neg.operation='SCALE'; neg.inputs['Scale'].default_value=-1; l.new(geo.outputs['Incoming'],neg.inputs[0])
LO,HI=float(os.environ.get('LO',.10 if SHAPE=='flat' else .21)),float(os.environ.get('HI',2.1 if SHAPE=='flat' else 1.9))
l.new(lean(n,l,neg.outputs[0],LO*GL[2],HI*GL[2]),em.inputs[1])
mu=n.new('ShaderNodeMath'); mu.operation='MULTIPLY'; mu.inputs[1].default_value=float(os.environ.get('MIX',GL[1])); mx=n.new('ShaderNodeMixShader')

SH=float(os.environ.get('SHEEN',.05)); CA=float(os.environ.get('CAUS',.34)); BT=float(os.environ.get('BAND',.75))
def mix(a,bb,fac,k,mode='MIX'):
    q=n.new('ShaderNodeMix'); q.data_type='RGBA'; q.blend_type=mode; q.clamp_factor=False
    h=n.new('ShaderNodeMath'); h.operation='MULTIPLY'; h.inputs[1].default_value=k; l.new(fac,h.inputs[0]); l.new(h.outputs[0],q.inputs[0])
    for z_,w_ in ((q.inputs[6],a),(q.inputs[7],bb)):
        if isinstance(w_,tuple): z_.default_value=w_
        else: l.new(w_,z_)
    return q.outputs[2]
base=mix(rp.outputs[0],APP if WHITE else (1,1,1,1),T1.outputs[0],SH); l.new(base,b.inputs['Base Color'])
glow=mix(rp.outputs[0],GL[0],T2.outputs[0],CA)   # focused light in the shadow
l.new(glow,b.inputs['Emission Color'])
es=n.new('ShaderNodeMath'); es.operation='MULTIPLY_ADD'; es.inputs[1].default_value=CA; es.inputs[2].default_value=.12; l.new(T2.outputs[0],es.inputs[0]); l.new(es.outputs[0],b.inputs['Emission Strength'])
deep=tuple(x*.62 for x in GL[0][:3])+(1,)
l.new(mix(deep,tuple(min(1.6,x*1.35+.12) for x in GL[0][:3])+(1,),T1.outputs[0],BT),em.inputs[0])
gt=n.new('ShaderNodeMath'); gt.operation='GREATER_THAN'; gt.inputs[1].default_value=.5; l.new(lp.outputs['Transmission Depth'],gt.inputs[0]); l.new(gt.outputs[0],mu.inputs[0]); l.new(mu.outputs[0],mx.inputs[0]); l.new(b.outputs[0],mx.inputs[1]); l.new(em.outputs[0],mx.inputs[2]); l.new(mx.outputs[0],n['Material Output'].inputs['Surface'])

# ---- light: studio softboxes seen in the glass, sun-ish key from top left for shadow/caustic
def area(loc,sx,sy,pw,c=(1,1,1),cam=False,tgt=(0,0,0)):
    L=bpy.data.lights.new('a','AREA'); L.shape='RECTANGLE'; L.size=sx; L.size_y=sy; L.energy=pw; L.color=c
    o=bpy.data.objects.new('a',L); S.collection.objects.link(o); o.location=loc
    o.rotation_euler=(Vector(tgt)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); o.visible_camera=cam
    return o
key=area((-4.2,5.6,7.5),1.6,1.6,float(os.environ.get('KEY',450)),(1,.97,.92))
area((-7,1,3.2),1.0,6,130); area((0,7.5,3.0),6,.8,150); area((6.5,-3.5,2.6),.8,5,90,(1,.93,.8)); area((0,0,13),9,9,60)
if SHAPE=='flat':   # a window reflected in the flat face; seen by the glass only, lights nothing
    pm=bpy.data.meshes.new('win'); a,bb=Vector((.62,-.78,0)),Vector((.78,.62,0)); c0=Vector((-.15,.35,13))
    pm.from_pydata([tuple(c0+a*u+bb*w) for u,w in ((0,-9),(0,9),(-7,9),(-7,-9))],[],[(0,1,2,3)])
    M,n,l=mat('win'); em=n.new('ShaderNodeEmission'); em.inputs[1].default_value=float(os.environ.get('WIN',3.5)); l.new(em.outputs[0],n['Material Output'].inputs['Surface']); pm.materials.append(M)
    po=bpy.data.objects.new('win',pm); S.collection.objects.link(po)
    po.visible_camera=po.visible_diffuse=po.visible_transmission=po.visible_shadow=False
W=bpy.data.worlds.new('w'); S.world=W; W.use_nodes=True; W.node_tree.nodes['Background'].inputs[0].default_value=(.75,.85,1,1); W.node_tree.nodes['Background'].inputs[1].default_value=.32
wn,wl=W.node_tree.nodes,W.node_tree.links; lp=wn.new('ShaderNodeLightPath'); b2=wn.new('ShaderNodeBackground'); b2.inputs[0].default_value=GL[0]; b2.inputs[1].default_value=float(os.environ.get('RIM',.75)); wm=wn.new('ShaderNodeMixShader')
tc=wn.new('ShaderNodeTexCoord'); wl.new(lean(wn,wl,tc.outputs['Generated'],LO*.8,HI*1.1),b2.inputs[1])
gt=wn.new('ShaderNodeMath'); gt.operation='GREATER_THAN'; gt.inputs[1].default_value=.5; wl.new(lp.outputs['Transmission Depth'],gt.inputs[0]); wl.new(gt.outputs[0],wm.inputs[0]); wl.new(wn['Background'].outputs[0],wm.inputs[1]); wl.new(b2.outputs[0],wm.inputs[2]); wl.new(wm.outputs[0],wn['World Output'].inputs[0])
cam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); S.collection.objects.link(co); S.camera=co
co.location=(0,0,22); cam.angle=2*math.atan(2.56/22)
S.render.engine='CYCLES'; c=S.cycles; c.device='CPU'; c.samples=spp; c.use_denoising=True; c.denoiser='OPENIMAGEDENOISE'
c.max_bounces=16; c.transmission_bounces=14; c.glossy_bounces=6; c.caustics_refractive=True; c.caustics_reflective=False; c.blur_glossy=.6; c.sample_clamp_indirect=6
S.render.film_transparent=True; S.render.resolution_x=S.render.resolution_y=size
S.view_settings.view_transform='Standard'; S.view_settings.look='None'
S.render.image_settings.file_format='PNG'; S.render.image_settings.color_mode='RGBA'; S.render.filepath=out
bpy.ops.render.render(write_still=True)
