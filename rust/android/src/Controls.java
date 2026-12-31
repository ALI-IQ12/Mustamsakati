package iq.mustamsakati.paperstable;

import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.text.*;
import android.view.*;
import android.view.inputmethod.EditorInfo;
import android.widget.*;
import java.util.*;
import org.json.*;
import static iq.mustamsakati.paperstable.Words.tr;
import static iq.mustamsakati.paperstable.StudioSheet.*;

/** Panels edit a draft. The Rust model receives one event only after acceptance. */
final class Controls {
    private final Owner owner;
    private final Events events;
    private StudioSheet ui;
    Controls(Owner owner,Events events){this.owner=owner;this.events=events;}
    private StudioSheet start(int icon,String title){return ui=new StudioSheet(owner,icon,title);}
    private void send(String action,String value){ui.commit(()->events.send(action,value));}
    static double number(EditText f){
        String raw=f.getText().toString().trim().replace('٫','.').replace(',','.').replace('،','.');
        StringBuilder ascii=new StringBuilder();
        for(char c:raw.toCharArray())ascii.append(Character.isDigit(c)?Character.forDigit(Character.digit(c,10),10):c);
        try{double n=Double.parseDouble(ascii.toString());if(Double.isFinite(n))return n;}
        catch(NumberFormatException ignored){}
        return 0;
    }
    private LinearLayout dimension(String label,EditText input){
        LinearLayout col=ui.column(),caption=ui.row();
        caption.addView(ui.text(tr(label),14,true,ui.s.ink),weight());
        caption.addView(ui.text(Words.en?"mm":"مم",13,false,ui.s.sub));
        caption.setPadding(ui.dp(4),0,ui.dp(4),ui.dp(5));col.addView(caption,MATCH,WRAP);
        col.addView(input,MATCH,WRAP);
        return col;
    }
    private void size(JSONArray size)throws JSONException{
        StudioSheet p=start(R.drawable.credit_card,"قياس البطاقة");
        MeasureCard diagram=new MeasureCard(p);
        p.body.addView(diagram,MATCH,Math.min(p.dp(163),p.screenHeight()/4));
        EditText w=p.field("العرض",MeasureCard.number(size.getDouble(0)),true);
        EditText h=p.field("الارتفاع",MeasureCard.number(size.getDouble(1)),true);
        w.setTag("width");h.setTag("height");
        h.setId(View.generateViewId());w.setNextFocusForwardId(h.getId());
        w.setImeOptions(EditorInfo.IME_ACTION_NEXT|EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        LinearLayout pair=p.row();
        pair.addView(dimension("العرض",w),weight());p.spacer(pair,12);
        pair.addView(dimension("الارتفاع",h),weight());p.add(pair,12);
        LinearLayout tools=p.row();
        TextView restore=p.button(tr("القياس القياسي"),p.s.soft,p.s.primary,()->{
            w.setText("85.60");h.setText("53.98");p.panel.requestFocus();
        });
        restore.setTag("standard");tools.addView(restore,weight());p.spacer(tools,8);
        TextView swap=p.button(tr("تبديل الأبعاد"),p.s.fill,p.s.ink,()->{
            String old=w.getText().toString();w.setText(h.getText().toString());h.setText(old);p.panel.requestFocus();
        });
        swap.setTag("swap");tools.addView(swap,weight());p.add(tools,10);
        p.note(Words.en?tr("العرض 10–132 مم والارتفاع 10–180 مم"):"العرض \u206610–132\u2069 مم والارتفاع \u206610–180\u2069 مم");
        Runnable draw=()->{
            double x=number(w),y=number(h);
            if(x>=10&&x<=132&&y>=10&&y<=180)diagram.update(x,y);
            // Keep the last valid proportions while the user edits one number.
        };
        watch(w,draw);watch(h,draw);draw.run();
        Runnable apply=()->{
            double x=number(w),y=number(h);
            if(x<10||x>132){p.invalid(w,"أدخل عرضًا بين 10 و132 مم");return;}
            if(y<10||y>180){p.invalid(h,"أدخل ارتفاعًا بين 10 و180 مم");return;}
            send("size","["+x+","+y+"]");
        };
        h.setOnEditorActionListener((v,action,e)->{if(action!=EditorInfo.IME_ACTION_DONE)return false;apply.run();return true;});
        p.footer("تطبيق",apply);p.show();
    }
    void ruler(){
        StudioSheet p=start(R.drawable.ruler,"معايرة الطابعة");
        p.note(tr("اطبع بحجم 100٪ دون ملاءمة. قِس المسافة بين الخطين الطويلين وأدخلها بالملليمتر."));
        p.action(R.drawable.printer,tr("طباعة المسطرة"),()->Sheets.ruler(p.host));
        EditText value=p.field("الطول المقاس بالملليمتر","100",true);
        value.setTag("length");p.add(dimension("الطول المقاس بالملليمتر",value),12);
        TextView scale=p.text("",15,true,p.s.primary);p.add(scale,6);
        Runnable update=()->{
            double n=number(value);
            scale.setText(n<95.2||n>105.3?"":tr("مقياس الطباعة")+"   "+String.format(Locale.US,"%.2f%%",Math.max(95,Math.min(105,10000/n))));
        };
        watch(value,update);update.run();
        p.footer("تطبيق",()->{
            double mm=number(value);
            if(mm<95.2||mm>105.3){p.invalid(value,"أدخل قياسًا بين 95.2 و105.3 مم");return;}
            send("ruler_apply",Double.toString(mm));
        });
        p.show();
    }
    void rename(String index){
        StudioSheet p=start(R.drawable.square_pen,"تسمية الملف");
        EditText field=p.field("عنوان ملف PDF","",false);
        field.setTag("filename");field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(90)});
        p.add(field,6);
        p.footer("حفظ",()->{
            String name=field.getText().toString().trim();
            if(name.isEmpty()){p.invalid(field,"أدخل عنوان الملف");return;}
            send("pdf_title:"+index,name);
        });p.show();
    }
    void replace(String index){
        StudioSheet p=start(R.drawable.image_plus,"استبدال الصورة");
        p.note(tr("تُحفظ الصورة السابقة في السلة بعد اعتماد الصورة الجديدة."));
        p.action(R.drawable.images,tr("الاستوديو"),()->send("replace_image:"+index,"gallery"));
        p.action(R.drawable.camera,tr("الكاميرا"),()->send("replace_image:"+index,"camera"));
        p.show();
    }

    private final class Preview {
        final ImageView image;
        private Bitmap after;
        private final Bitmap before;
        private boolean original,sampling;
        private int[] next;
        Preview(ImageView v){
            // Compare with the current masked edit, never expose unredacted pixels.
            image=v;after=events.image("preview.jpg");before=after;
            image.setImageBitmap(after);
        }
        void compare(TextView button){
            if(before==null)return;
            original=!original;
            image.setImageBitmap(original?before:after);
            button.setText(tr(original?"بعد":"قبل"));button.setSelected(original);
        }
        void sample(int[] values){
            if(sampling){next=values.clone();return;}
            sampling=true;
            events.adjustPreview(values.clone(),art->{
                sampling=false;
                if(!ui.dialog.isShowing())return;
                if(art!=null){after=art;if(!original)image.setImageBitmap(art);}
                if(next!=null){int[] latest=next;next=null;sample(latest);}
            });
        }
    }
    private void strength(JSONObject data)throws JSONException{
        StudioSheet p=start(R.drawable.wand_sparkles,"ضبط محسّن 4");
        JSONArray a=data.getJSONArray("values");
        int[] values={a.getInt(1),a.getInt(0),data.getInt("haze"),a.getInt(3),a.getInt(4),a.getInt(2),a.getInt(5)};
        int[] initial=values.clone();
        FrameLayout stage=new FrameLayout(p.host);
        stage.setBackground(p.shape(p.s.dark?p.s.base:p.s.fill,17,p.s.line));stage.setClipToOutline(true);
        ImageView image=new ImageView(p.host);image.setScaleType(ImageView.ScaleType.FIT_CENTER);
        image.setContentDescription(tr("معاينة التحسين"));image.setPadding(p.dp(9),p.dp(7),p.dp(9),p.dp(7));
        stage.addView(image,MATCH,MATCH);
        Preview preview=new Preview(image);
        p.pin(stage,Math.min(p.dp(245),Math.max(p.dp(104),p.screenHeight()*27/100)));
        TextView before=p.button(tr("قبل"),p.s.soft,p.s.primary,()->{});
        before.setMinHeight(p.dp(39));before.setOnClickListener(v->preview.compare(before));
        before.setContentDescription(tr("مقارنة"));before.setTag("compare");
        if(preview.before!=null)p.header.addView(before,p.header.getChildCount()-1,new LinearLayout.LayoutParams(p.dp(56),WRAP));
        String[] titles={"السكنر","الظلال","الغشاوة","البقع","الألوان","الوضوح","الإضاءة"};
        int[] icons={R.drawable.scan_text,R.drawable.contrast,R.drawable.sun,R.drawable.brush,R.drawable.palette,R.drawable.focus,R.drawable.sun_medium};
        SeekBar[] bars=new SeekBar[values.length];
        p.body.setPadding(0,p.dp(6),0,0);
        for(int i=0;i<values.length;i++){
            final int j=i;String label=tr(titles[j]);
            LinearLayout line=p.row();
            line.addView(p.icon(icons[j],p.s.primary,27,4,0));p.spacer(line,4);
            TextView caption=p.text(label,14,true,p.s.ink);p.fit(caption,14);
            line.addView(caption,p.dp(Words.en?61:57),p.dp(48));
            SeekBar bar=new SeekBar(p.host);bars[j]=bar;bar.setTag("bar"+j);
            bar.setContentDescription(label);
            LayerDrawable track=new LayerDrawable(new Drawable[]{
                p.shape(p.tint(p.s.sub,88),3,0),
                new ScaleDrawable(p.shape(p.s.primary,3,0),Gravity.LEFT,1f,-1f)
            });
            track.setId(0,android.R.id.background);track.setId(1,android.R.id.progress);
            for(int layer=0;layer<2;layer++){
                track.setLayerHeight(layer,p.dp(5));
                track.setLayerGravity(layer,Gravity.CENTER_VERTICAL|Gravity.FILL_HORIZONTAL);
            }
            bar.setProgressDrawable(track);bar.setMax(100);
            bar.setProgressTintList(ColorStateList.valueOf(p.s.primary));
            bar.setProgressBackgroundTintList(ColorStateList.valueOf(p.tint(p.s.sub,88)));
            bar.setProgress(values[j]);
            bar.setSplitTrack(false);bar.setBackground(null);
            GradientDrawable thumb=p.shape(p.s.primary,12,0);
            thumb.setSize(p.dp(19),p.dp(19));thumb.setStroke(p.dp(2),p.s.surface);bar.setThumb(thumb);
            bar.setThumbOffset(p.dp(9));bar.setPadding(p.dp(13),0,p.dp(13),0);
            line.addView(bar,new LinearLayout.LayoutParams(0,p.dp(48),1));
            TextView number=p.text(values[j]+"%",13,true,p.s.primary);
            number.setGravity(Gravity.CENTER);number.setTextDirection(View.TEXT_DIRECTION_LTR);
            number.setBackground(p.shape(p.s.soft,10,0));p.fit(number,13);
            line.addView(number,p.dp(49),p.dp(30));p.add(line,0);
            bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
                public void onProgressChanged(SeekBar b,int v,boolean user){
                    values[j]=v;number.setText(v+"%");if(user)preview.sample(values);
                }
                public void onStartTrackingTouch(SeekBar b){}
                public void onStopTrackingTouch(SeekBar b){}
            });
        }
        TextView reset=p.button(tr("إعادة الضبط"),p.s.fill,p.s.primary,()->{
            for(int i=0;i<values.length;i++)bars[i].setProgress(initial[i]);
            preview.sample(values);
        });
        reset.setTag("reset");reset.setMinHeight(p.dp(43));p.add(reset,4);
        p.footer("تطبيق",()->send("set_strength",Arrays.toString(values)));
        p.show();preview.sample(values);
    }
    private Switch toggle(String label,boolean on){
        StudioSheet p=ui;
        Switch v=new Switch(p.host);
        int[][] states={{android.R.attr.state_checked},{}};
        v.setTrackTintList(new ColorStateList(states,new int[]{p.tint(p.s.primary,95),p.tint(p.s.sub,80)}));
        v.setThumbTintList(new ColorStateList(states,new int[]{p.s.primary,p.s.sub}));
        v.setSwitchMinWidth(p.dp(44));v.setSwitchPadding(p.dp(8));v.setMinHeight(p.dp(53));
        v.setText(tr(label));v.setTypeface(p.s.bold);v.setTextColor(p.s.ink);v.setTextSize(15);
        v.setPaddingRelative(p.dp(14),p.dp(6),p.dp(10),p.dp(6));
        v.setBackground(new RippleDrawable(ColorStateList.valueOf(p.tint(p.s.primary,40)),p.shape(p.s.fill,15,0),null));
        v.setChecked(on);p.add(v,6);return v;
    }
    private JSONArray flags(Switch... items){
        JSONArray f=new JSONArray();
        for(Switch item:items)f.put(item.isChecked());
        return f;
    }
    private void scan(JSONObject pref)throws JSONException{
        StudioSheet p=start(R.drawable.scan,"خيارات المسح والتحسين");
        Switch edge=toggle("تحديد تلقائي للحواف",!pref.getBoolean("manual_edges"));
        Switch enhance=toggle("تحسين الصور الجديدة",!pref.getBoolean("original"));
        Switch steady=toggle("التقاط عند الثبات",pref.getBoolean("steady"));
        Switch burst=toggle("الأوضح من ثلاث",pref.getBoolean("burst"));
        Switch reset=toggle("استعادة التحسين التلقائي حسب النوع",false);
        p.note(tr("اختر حفظ كافتراضي من محرر الصور لتثبيت إعداداتك."));
        p.footer("حفظ",()->send("scan_flags",flags(edge,enhance,steady,burst,reset).toString()));p.show();
    }
    private void paper(JSONObject data)throws JSONException{
        StudioSheet p=start(R.drawable.layers,"قوالب الطباعة والتوزيع");
        JSONObject t=data.getJSONObject("current"),list=data.getJSONObject("templates");
        Switch edge=toggle("السماح بالسحب حتى حافة الورقة",t.getBoolean("edge"));
        Switch pack=toggle("جمع البطاقات في الصف نفسه",t.getBoolean("pack"));
        Switch rotate=toggle("تدوير الورقة لاحتواء الوجهين",t.getBoolean("landscape"));
        p.note(tr("تطبيق التوزيع يعيد ترتيب البطاقات. قد تقص الطابعة الهوامش."));
        p.section("حفظ إعدادات الورقة الحالية");
        LinearLayout edit=p.row();
        EditText name=p.field("اسم القالب","",false);name.setTag("profile");
        edit.addView(name,weight());p.spacer(edit,8);
        TextView store=p.button(tr("حفظ القالب"),p.s.soft,p.s.primary,()->{
            String key=name.getText().toString().trim();
            if(key.isEmpty()||key.codePointCount(0,key.length())>48){p.invalid(name,"أدخل اسمًا من 1 إلى 48 حرفًا");return;}
            if(!list.has(key)&&list.length()>=64){p.invalid(name,"احذف قالبًا قبل إضافة آخر");return;}
            Runnable save=()->send("profile_store",new JSONArray().put(key).put(flags(edge,pack,rotate)).toString());
            if(list.has(key))p.confirm(R.drawable.layers,"استبدال القالب؟",key,"استبدال",false,save);
            else save.run();
        });
        store.setTag("store");edit.addView(store,p.dp(110),WRAP);p.add(edit,7);
        if(list.length()>0)p.section("القوالب المحفوظة");
        for(Iterator<String> it=list.keys();it.hasNext();){
            String key=it.next();JSONObject saved=list.getJSONObject(key);
            String size=new String[]{"A4","A5","Letter"}[saved.getInt("paper")];
            LinearLayout line=p.row();line.setBackground(p.shape(p.s.fill,15,0));
            LinearLayout entry=p.column();entry.setPadding(p.dp(14),p.dp(7),p.dp(14),p.dp(7));
            entry.addView(p.text(key,15,true,p.s.ink),MATCH,WRAP);
            TextView details=p.text(size+"   ·   "+MeasureCard.number(saved.getInt("gap")/2.0)+" mm",13,false,p.s.sub);
            details.setTextDirection(View.TEXT_DIRECTION_LTR);entry.addView(details,MATCH,WRAP);
            p.press(entry,15,()->send("profile_use",key));line.addView(entry,weight());
            line.addView(p.iconAction(R.drawable.trash_2,tr("حذف")+" "+key,p.s.danger,()->
                p.confirm(R.drawable.trash_2,"حذف القالب؟",key,"حذف",true,()->send("profile_delete",key))));
            p.add(line,6);
        }
        p.footer("تطبيق التوزيع",()->send("paper_flags",flags(edge,pack,rotate).toString()));p.show();
    }
    private void crop(JSONObject data)throws JSONException{
        StudioSheet p=start(R.drawable.crop,"اختر حدود المستمسك");
        Bitmap src=events.image("preview.jpg");
        if(src==null){p.note(tr("تعذّرت المعاينة"));p.show();return;}
        JSONArray items=data.getJSONArray("items");
        for(int i=0;i<items.length();i+=2){
            LinearLayout row=p.row();
            for(int n=i;n<i+2;n++){
                if(n>i)p.spacer(row,8);
                if(n==items.length()){row.addView(new Space(p.host),weight());break;}
                JSONObject item=items.getJSONObject(n);JSONArray corners=item.getJSONArray("quad");
                float[] xy=new float[8];
                for(int j=0;j<8;j++)xy[j]=(float)corners.getJSONArray(j/2).getDouble(j%2);
                LinearLayout cell=p.column();cell.setBackground(p.shape(p.s.fill,16,p.s.line));
                cell.setPadding(p.dp(7),p.dp(7),p.dp(7),p.dp(5));
                View preview=new View(p.host){
                    final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
                    final Path border=new Path();
                    final RectF area=new RectF();
                    protected void onDraw(Canvas canvas){
                        float scale=Math.min((getWidth()-p.dp(6))/(float)src.getWidth(),(getHeight()-p.dp(6))/(float)src.getHeight());
                        if(scale<=0)return;
                        float w=src.getWidth()*scale,h=src.getHeight()*scale;
                        canvas.save();canvas.translate((getWidth()-w)/2,(getHeight()-h)/2);
                        area.set(0,0,w,h);ink.setStyle(Paint.Style.FILL);ink.setColor(Color.WHITE);
                        canvas.drawBitmap(src,null,area,ink);
                        border.rewind();border.moveTo(xy[0]*w,xy[1]*h);
                        for(int j=2;j<8;j+=2)border.lineTo(xy[j]*w,xy[j+1]*h);
                        border.close();
                        canvas.save();canvas.clipOutPath(border);ink.setColor(0x90000000);canvas.drawRect(area,ink);canvas.restore();
                        ink.setStyle(Paint.Style.STROKE);ink.setStrokeJoin(Paint.Join.ROUND);
                        ink.setStrokeWidth(p.dp(4));ink.setColor(p.s.surface);canvas.drawPath(border,ink);
                        ink.setStrokeWidth(p.dp(2));ink.setColor(p.s.primary);canvas.drawPath(border,ink);
                        canvas.restore();
                    }
                };
                cell.addView(preview,MATCH,p.dp(131));
                String title=tr(item.getString("label"))+"  ·  "+(n+1);
                TextView label=p.text(title,14,true,p.s.ink);label.setGravity(Gravity.CENTER);
                cell.addView(label,MATCH,WRAP);
                p.press(cell,16,()->send("candidate",corners.toString()));row.addView(cell,weight());
            }
            p.add(row,8);
        }
        p.show();
    }
    interface Save {void run(String mark,char[] key,int mode);}
    void protect(String stamp,java.util.function.Consumer<String> preview,Save save){
        StudioSheet p=start(R.drawable.lock_keyhole,"حماية نسخة PDF");
        p.note(tr("اختر حماية بكلمة مرور أو علامة مائية أو كليهما. لا تتغير الملفات المحفوظة سابقًا."));
        EditText title=p.field("نص العلامة المائية",stamp,false);
        title.setFilters(new InputFilter[]{new InputFilter.LengthFilter(64)});title.setTag("mark");
        title.setImeOptions(EditorInfo.IME_ACTION_NEXT);p.add(title,9);
        EditText key=p.field("كلمة المرور · ٨ أحرف على الأقل","",false);
        key.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        key.setHorizontallyScrolling(false);key.setTypeface(p.s.regular);key.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        key.setTag("secret");p.add(key,8);p.onClose(()->key.getText().clear());
        p.action(R.drawable.eye,tr("معاينة العلامة"),()->p.commit(()->preview.accept(title.getText().toString().trim())));
        p.section("مكان الحفظ");
        RadioGroup choices=new RadioGroup(p.host);
        for(String choice:new String[]{"تنزيل فقط","الأرشيف فقط","الأرشيف وتنزيل نسخة"}){
            RadioButton button=new RadioButton(p.host);button.setId(View.generateViewId());
            button.setText(tr(choice));button.setTypeface(p.s.bold);button.setTextSize(15);button.setTextColor(p.s.ink);
            button.setMinHeight(p.dp(48));button.setPaddingRelative(p.dp(7),0,p.dp(7),0);
            button.setButtonTintList(new ColorStateList(new int[][]{{android.R.attr.state_checked},{}},new int[]{p.s.primary,p.s.sub}));
            StateListDrawable bg=new StateListDrawable();
            bg.addState(new int[]{android.R.attr.state_checked},p.shape(p.s.soft,14,0));
            bg.addState(new int[]{},p.shape(p.s.surface,14,0));button.setBackground(bg);
            choices.addView(button,MATCH,WRAP);
        }
        choices.check(choices.getChildAt(0).getId());p.add(choices,5);
        p.footer("حفظ نسخة",()->{
            String mark=title.getText().toString().trim();int n=key.length();
            if(n==0&&mark.isEmpty()){p.invalid(title,"أضف علامة أو كلمة مرور");return;}
            if(n>0&&n<8){p.invalid(key,"اختر كلمة أطول");return;}
            int mode=choices.indexOfChild(choices.findViewById(choices.getCheckedRadioButtonId()));
            char[] password=new char[n];key.getText().getChars(0,n,password,0);
            key.getText().clear();p.commit(()->save.run(mark,password,mode));
        });p.show();
    }
    private void review(JSONObject data)throws JSONException{
        JSONArray issues=data.getJSONArray("issues");String tag=data.getString("action");
        if(issues.length()==0){events.checked(tag);return;}
        StudioSheet p=start(R.drawable.clipboard_check,"مراجعة قبل التصدير");
        for(int i=0;i<issues.length();i++){
            LinearLayout line=p.row();line.setPadding(p.dp(5),p.dp(8),p.dp(5),p.dp(8));line.setBackground(p.shape(p.s.fill,14,0));
            line.addView(p.icon(R.drawable.info,p.s.danger,38,9,0));
            line.addView(p.text(Words.message(issues.getString(i)),15,false,p.s.ink),weight());p.add(line,6);
        }
        p.footer("متابعة",()->p.commit(()->events.checked(tag)));p.show();
    }
    void open(String raw)throws JSONException{
        JSONObject data=new JSONObject(raw);
        switch(data.getString("type")){
            case "size":size(data.getJSONArray("size"));break;
            case "strength":strength(data);break;
            case "scan":scan(data.getJSONObject("prefs"));break;
            case "paper":paper(data);break;
            case "check":review(data);break;
            case "crop":crop(data);break;
            case "small":{
                JSONArray q=data.optJSONArray("quad");
                StudioSheet p=start(R.drawable.crop,"التحديد أصغر بكثير");
                p.note(tr("قد يختفي جزء من المستمسك. راجع الحدود قبل الاعتماد."));
                p.footer("اعتماد",()->send(q==null?"confirmed_crop":"candidate:yes",q==null?"":q.toString()));p.show();break;
            }
            case "redraw":{
                StudioSheet p=start(R.drawable.eye_off,"مراجعة الحجب");
                p.note(tr("تغيير القص يتطلب إعادة رسم الحجب قبل الحفظ. يمكنك إلغاء القص للاحتفاظ بالحجب الحالي."));
                p.footer("متابعة",()->send("redraw_crop",""));p.show();break;
            }
            default:throw new JSONException("unknown panel");
        }
    }
}
