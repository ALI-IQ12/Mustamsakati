"""Convert the preview's existing perimeter network to a standalone LiteRT model.

Requires numpy, flatbuffers and tflite. No training data or network needed.
"""
from pathlib import Path
import ast
import numpy as np
import flatbuffers as fb
import tflite as t

src = Path("android/app/src/main/java/iq/mustamsakati/rebuild/BoundaryRanker.java").read_text()
def params(key):
    a = src.split(key + " = ", 1)[1].split(";", 1)[0]
    return ast.literal_eval(a.replace("{", "[").replace("}", "]"))
b = fb.Builder(4096)
def ints(seq):
    return b.CreateNumpyVector(np.array(seq,dtype="<i4"))
def offsets(items):
    b.StartVector(4,len(items),4)
    for x in reversed(items):
        b.PrependUOffsetTRelative(x)
    return b.EndVector()
t.BufferStart(b)
buffers=[t.BufferEnd(b)]
tensors=[]
def tensor(shape,name,data=None):
    buf=0
    if data is not None:
        vec=b.CreateByteVector(np.array(data,dtype="<f4").tobytes())
        t.BufferStart(b)
        t.BufferAddData(b,vec)
        buf=len(buffers)
        buffers.append(t.BufferEnd(b))
    v=ints(shape)
    label=b.CreateString(name)
    t.TensorStart(b)
    t.TensorAddShape(b,v)
    t.TensorAddName(b,label)
    t.TensorAddBuffer(b,buf)
    t.TensorAddType(b,t.TensorType.FLOAT32)
    tensors.append(t.TensorEnd(b))
    return len(tensors)-1
def opcode(n):
    t.OperatorCodeStart(b)
    t.OperatorCodeAddDeprecatedBuiltinCode(b,n)
    t.OperatorCodeAddBuiltinCode(b,n)
    return t.OperatorCodeEnd(b)
codes=[opcode(t.BuiltinOperator.FULLY_CONNECTED),opcode(t.BuiltinOperator.LOGISTIC)]
ops=[]
def op(idx,input_ids,y,opt=None):
    i,o=ints(input_ids),ints([y])
    t.OperatorStart(b)
    t.OperatorAddOpcodeIndex(b,idx)
    t.OperatorAddInputs(b,i)
    t.OperatorAddOutputs(b,o)
    if opt is not None:
        t.OperatorAddBuiltinOptionsType(b,t.BuiltinOptions.FullyConnectedOptions)
        t.OperatorAddBuiltinOptions(b,opt)
    ops.append(t.OperatorEnd(b))
x=tensor([1,9],"perimeter")
for i,(W,B) in enumerate(zip(params("WEIGHTS"),params("BIASES"))):
    w=np.array(W).T
    weight=tensor(w.shape,f"w{i}",w)
    bias=tensor([len(B)],f"b{i}",B)
    y=tensor([1,len(B)],f"layer{i}")
    t.FullyConnectedOptionsStart(b)
    if i<2:
        t.FullyConnectedOptionsAddFusedActivationFunction(b,t.ActivationFunctionType.RELU)
    op(0,[x,weight,bias],y,t.FullyConnectedOptionsEnd(b))
    x=y
z=tensor([1,1],"confidence")
op(1,[x],z)
tv,iv,ov,nv=offsets(tensors),ints([0]),ints([z]),offsets(ops)
name=b.CreateString("mustamsakati_boundary")
t.SubGraphStart(b)
t.SubGraphAddTensors(b,tv)
t.SubGraphAddInputs(b,iv)
t.SubGraphAddOutputs(b,ov)
t.SubGraphAddOperators(b,nv)
t.SubGraphAddName(b,name)
gv=offsets([t.SubGraphEnd(b)])
cv,bv=offsets(codes),offsets(buffers)
t.ModelStart(b)
t.ModelAddVersion(b,3)
t.ModelAddOperatorCodes(b,cv)
t.ModelAddSubgraphs(b,gv)
t.ModelAddBuffers(b,bv)
b.Finish(t.ModelEnd(b),file_identifier=b"TFL3")
target=Path("android/app/src/main/assets/boundary.tflite")
target.write_bytes(b.Output())
print("LiteRT model bytes",target.stat().st_size)
