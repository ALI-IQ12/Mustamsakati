package iq.mustamsakati.paperstable;

import android.app.Activity;
import android.app.Dialog;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.text.*;
import android.util.TypedValue;
import android.view.*;
import android.view.inputmethod.EditorInfo;
import android.widget.*;
import java.util.ArrayList;
import static iq.mustamsakati.paperstable.Words.tr;

/** App-owned panels, using the same palette and typefaces as the current Rust screen. */
final class StudioSheet {
    static final class Style {
        final int base,surface,ink,sub,soft,danger,fill,line,primary,onPrimary;
        final Typeface regular,bold;
        final boolean dark;
        Style(Activity a,int[] c,int font){
            base=c[0];surface=c[1];ink=c[2];sub=c[3];soft=c[4];danger=c[5];fill=c[6];line=c[7];primary=c[8];
            dark=base==Color.BLACK;onPrimary=dark?Color.BLACK:Color.WHITE;
            int[] normal={R.font.plex,R.font.almarai,R.font.tajawal,R.font.amiri};
            int[] strong={R.font.strong,R.font.almarai_bold,R.font.tajawal_bold,R.font.amiri_bold};
            regular=a.getResources().getFont(normal[font]);bold=a.getResources().getFont(strong[font]);
        }
    }
    /** Lifecycle owner. A deferred callback cannot stack sheets or overwrite a new screen. */
    static final class Owner {
        final Activity activity;
        Style style;
        final ArrayList<StudioSheet> stack=new ArrayList<>();
        Owner(Activity a){activity=a;}
        void set(int[] colors,int font){style=new Style(activity,colors,font);}
        void close(){
            for(StudioSheet panel:new ArrayList<>(stack))panel.dismiss();
            stack.clear();
        }
        boolean active(){return stack.stream().anyMatch(s->s.dialog.isShowing());}
    }
    interface Events {
        void send(String tag,String data);
        void checked(String tag);
        Bitmap image(String key);
        void adjustPreview(int[] input,java.util.function.Consumer<Bitmap> done);
    }
    final Owner owner;
    final Style s;
    final Activity host;
    final Dialog dialog;
    final LinearLayout panel,body,header;
    final FrameLayout shade;
    final ScrollView scroll;
    final TextView error;
    final int gap;
    private final float density;
    private Runnable cleanup;
    private boolean finished;
    private View content,pinned;
    private int pinLimit;
    static final int MATCH=-1,WRAP=-2;
    static LinearLayout.LayoutParams weight(){return new LinearLayout.LayoutParams(0,WRAP,1);}
    int dp(int n){return Math.round(density*n);}
    int screenHeight(){return host.getWindowManager().getCurrentWindowMetrics().getBounds().height();}
    int tint(int color,int alpha){return (color&0xffffff)|(alpha<<24);}
    GradientDrawable shape(int fill,int radius,int border){
        GradientDrawable d=new GradientDrawable();d.setColor(fill);d.setCornerRadius(dp(radius));
        if(border!=0)d.setStroke(Math.max(1,dp(1)),border);
        return d;
    }
    StudioSheet(Owner owner,int icon,String title){
        this.owner=owner;host=owner.activity;s=owner.style;density=host.getResources().getDisplayMetrics().density;
        gap=dp(10);
        dialog=new Dialog(host,android.R.style.Theme_Material_Light_NoActionBar);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        Window window=dialog.getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE|WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        window.setWindowAnimations(R.style.StudioMotion);
        window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        window.setDimAmount(s.dark?.66f:.43f);
        window.setStatusBarColor(Color.TRANSPARENT);window.setNavigationBarColor(Color.TRANSPARENT);
        window.setNavigationBarContrastEnforced(false);
        window.setDecorFitsSystemWindows(false);
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE|WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
        shade=new FrameLayout(host);
        shade.setLayoutDirection(Words.en?View.LAYOUT_DIRECTION_LTR:View.LAYOUT_DIRECTION_RTL);
        shade.setOnApplyWindowInsetsListener((v,in)->{
            Insets safe=in.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout()|WindowInsets.Type.ime());
            v.setPadding(safe.left,safe.top+dp(10),safe.right,safe.bottom);
            return in;
        });
        shade.setOnClickListener(v->dismiss());
        shade.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        panel=new LinearLayout(host){
            @Override protected void onMeasure(int w,int h){
                int width=Math.min(dp(560),MeasureSpec.getSize(w));
                if(pinned!=null){
                    int available=MeasureSpec.getSize(h);
                    pinned.getLayoutParams().height=Math.max(0,Math.min(pinLimit,Math.min(available*29/100,available-dp(225))));
                }
                super.onMeasure(MeasureSpec.makeMeasureSpec(width,MeasureSpec.EXACTLY),h);
            }
        };
        panel.setOrientation(LinearLayout.VERTICAL);panel.setClickable(true);
        panel.setFocusableInTouchMode(true);panel.setAccessibilityPaneTitle(tr(title));
        panel.setBackground(shape(s.surface,26,s.dark?tint(s.sub,45):0));
        int margin=dp(9);
        panel.setPadding(dp(16),0,dp(16),dp(14));
        FrameLayout.LayoutParams wrap=new FrameLayout.LayoutParams(MATCH,WRAP,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
        wrap.setMargins(margin,0,margin,margin);shade.addView(panel,wrap);
        LinearLayout top=column();top.setGravity(Gravity.CENTER_HORIZONTAL);
        LinearLayout.LayoutParams grab=new LinearLayout.LayoutParams(dp(38),dp(4));
        grab.setMargins(0,dp(10),0,dp(6));
        View handle=new View(host);handle.setBackground(shape(tint(s.sub,90),4,0));top.addView(handle,grab);
        header=row();
        header.addView(icon(icon,s.primary,40,10,s.soft));
        spacer(header,10);
        TextView heading=text(tr(title),19,true,s.ink);heading.setAccessibilityHeading(true);
        header.addView(heading,weight());
        header.addView(iconAction(R.drawable.x,tr("إغلاق"),s.sub,()->dismiss()));
        top.addView(header,MATCH,WRAP);top.setPadding(0,0,0,dp(9));panel.addView(top,MATCH,WRAP);
        top.setOnTouchListener(new View.OnTouchListener(){
            float start;
            public boolean onTouch(View v,MotionEvent e){
                switch(e.getActionMasked()){
                    case MotionEvent.ACTION_DOWN:panel.animate().cancel();start=e.getRawY();return true;
                    case MotionEvent.ACTION_MOVE:panel.setTranslationY(Math.max(0,e.getRawY()-start));return true;
                    case MotionEvent.ACTION_UP:if(panel.getTranslationY()>Math.min(dp(90),panel.getHeight()/4)){dismiss();return true;}
                }
                panel.animate().translationY(0).setDuration(140).start();return true;
            }
        });
        body=column();body.setPadding(0,dp(3),0,dp(5));
        scroll=new ScrollView(host);scroll.setVerticalScrollBarEnabled(false);scroll.addView(body,MATCH,WRAP);
        content=scroll;
        panel.addView(scroll,new LinearLayout.LayoutParams(MATCH,WRAP,1));
        error=text("",13,true,s.danger);error.setPadding(dp(4),dp(5),dp(4),0);
        error.setVisibility(View.GONE);error.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        panel.addView(error,MATCH,WRAP);
        dialog.setContentView(shade);
        dialog.setOnDismissListener(d->{
            owner.stack.remove(this);
            if(cleanup!=null)cleanup.run();
        });
    }
    void onClose(Runnable r){cleanup=r;}
    void pin(View view,int h){
        pinned=view;pinLimit=h;panel.addView(view,1,new LinearLayout.LayoutParams(MATCH,h));
    }
    void custom(View v,int height){
        int at=panel.indexOfChild(content);panel.removeView(content);content=v;
        panel.addView(v,at,new LinearLayout.LayoutParams(MATCH,height,1));
    }
    void show(){
        if(!host.isFinishing()&&!host.isDestroyed()&&!finished){
            owner.stack.add(this);panel.requestFocus();
            dialog.show();
            dialog.getWindow().setLayout(MATCH,MATCH);
            shade.requestApplyInsets();
        }
    }
    void dismiss(){finished=true;dialog.dismiss();}
    void commit(Runnable action){
        if(!finished&&dialog.isShowing()&&!host.isFinishing()&&!host.isDestroyed()){
            dismiss();action.run();
        }
    }
    void invalid(EditText field,String msg){
        error.setText(tr(msg));error.setVisibility(View.VISIBLE);
        if(field!=null){
            field.requestFocus();field.selectAll();
            field.post(()->field.requestRectangleOnScreen(new Rect(0,0,field.getWidth(),field.getHeight()),false));
        }
    }
    void clearError(){error.setVisibility(View.GONE);}
    LinearLayout column(){LinearLayout box=new LinearLayout(host);box.setOrientation(LinearLayout.VERTICAL);return box;}
    LinearLayout row(){LinearLayout box=new LinearLayout(host);box.setGravity(Gravity.CENTER_VERTICAL);return box;}
    void spacer(LinearLayout row,int w){row.addView(new Space(host),dp(w),1);}
    void add(View child,int before){LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(MATCH,WRAP);p.topMargin=dp(before);body.addView(child,p);}
    TextView text(String label,int size,boolean strong,int color){
        TextView v=new TextView(host);v.setText(label);v.setTextColor(color);v.setTextSize(size);
        v.setTypeface(strong?s.bold:s.regular);v.setGravity(Gravity.CENTER_VERTICAL|Gravity.START);v.setLineSpacing(dp(1),1f);
        return v;
    }
    void fit(TextView t,int max){
        t.setMaxLines(1);t.setAutoSizeTextTypeUniformWithConfiguration(10,max,1,TypedValue.COMPLEX_UNIT_SP);
    }
    void note(String message){TextView t=text(message,14,false,s.sub);t.setPadding(dp(3),dp(3),dp(3),dp(3));add(t,2);}
    void section(String title){add(text(tr(title),15,true,s.ink),12);}
    ImageView icon(int resource,int color,int size,int pad,int bg){
        ImageView v=new ImageView(host);v.setImageResource(resource);v.setColorFilter(color);
        v.setScaleType(ImageView.ScaleType.FIT_CENTER);v.setPadding(dp(pad),dp(pad),dp(pad),dp(pad));
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(size),dp(size)));
        if(bg!=0)v.setBackground(shape(bg,14,0));
        v.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);return v;
    }
    void press(View v,int radius,Runnable tap){
        v.setForeground(new RippleDrawable(ColorStateList.valueOf(tint(s.primary,45)),null,shape(Color.WHITE,radius,0)));
        v.setFocusable(true);v.setOnClickListener(view->tap.run());
    }
    ImageView iconAction(int resource,String desc,int color,Runnable tap){
        ImageView v=icon(resource,color,44,12,0);v.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_YES);
        v.setContentDescription(desc);press(v,20,tap);return v;
    }
    TextView button(String caption,int bg,int fg,Runnable tap){
        TextView v=text(caption,16,true,fg);v.setGravity(Gravity.CENTER);v.setMinHeight(dp(50));
        v.setPadding(dp(8),dp(6),dp(8),dp(6));v.setBackground(shape(bg,15,0));fit(v,16);
        v.setAccessibilityDelegate(new View.AccessibilityDelegate(){
            @Override public void onInitializeAccessibilityNodeInfo(View view,android.view.accessibility.AccessibilityNodeInfo info){
                super.onInitializeAccessibilityNodeInfo(view,info);info.setClassName(Button.class.getName());
            }
        });
        press(v,15,tap);return v;
    }
    void footer(String label,Runnable action){footer(label,action,false);}
    void footer(String label,Runnable action,boolean destructive){
        LinearLayout row=row();row.setPadding(0,dp(11),0,0);
        TextView yes=button(tr(label),destructive?s.danger:s.primary,s.onPrimary,action);yes.setTag("apply");
        row.addView(yes,new LinearLayout.LayoutParams(0,WRAP,1.7f));spacer(row,10);
        TextView no=button(tr("إلغاء"),s.fill,s.ink,this::dismiss);no.setTag("cancel");
        row.addView(no,weight());panel.addView(row,MATCH,WRAP);
    }
    void action(int icon,String label,Runnable run){
        LinearLayout line=row();line.setBackground(shape(s.fill,15,0));line.setPadding(dp(7),dp(4),dp(7),dp(4));
        line.addView(icon(icon,s.primary,42,10,0));line.addView(text(label,15,true,s.ink),weight());
        ImageView arrow=icon(R.drawable.chevron_left,s.sub,32,8,0);if(Words.en)arrow.setRotation(180);
        line.addView(arrow);press(line,15,run);add(line,7);
    }
    static void watch(EditText f,Runnable changed){
        f.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){}
            public void afterTextChanged(Editable e){changed.run();}
        });
    }
    EditText field(String hint,String content,boolean decimal){
        EditText f=new EditText(host);
        f.setSingleLine(true);
        // Keep the resting text inside its real width even before the first pre-draw.
        f.setHorizontallyScrolling(false);
        f.setTextAlignment(decimal?View.TEXT_ALIGNMENT_CENTER:View.TEXT_ALIGNMENT_VIEW_START);
        f.setHint(tr(hint));f.setContentDescription(tr(hint));
        f.setSaveEnabled(false);f.setImeOptions(EditorInfo.IME_ACTION_DONE|EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        if(decimal){
            f.setKeyListener(android.text.method.DigitsKeyListener.getInstance("0123456789٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹.,٫،"));
            f.setRawInputType(InputType.TYPE_CLASS_NUMBER|InputType.TYPE_NUMBER_FLAG_DECIMAL);
            f.setTextDirection(View.TEXT_DIRECTION_LTR);
        }
        f.setTypeface(decimal?s.bold:s.regular);f.setTextSize(decimal?19:16);
        f.setTextColor(s.ink);f.setHintTextColor(s.sub);f.setText(content);f.setSelectAllOnFocus(true);
        f.setMinHeight(dp(52));f.setPadding(dp(13),dp(7),dp(13),dp(7));
        f.setGravity(Gravity.CENTER_VERTICAL|(decimal?Gravity.CENTER_HORIZONTAL:Gravity.START));
        GradientDrawable cursor=shape(s.primary,1,0);cursor.setSize(dp(2),dp(24));
        f.setTextCursorDrawable(cursor);f.setHighlightColor(tint(s.primary,75));
        f.setBackground(shape(s.fill,14,s.line));
        // Only scroll when the line exceeds the available space. An unbounded line
        // misplaces short centered and right-aligned values during a focus change.
        Runnable scrollIfLong=()->{
            int space=f.getWidth()-f.getTotalPaddingLeft()-f.getTotalPaddingRight()-dp(3);
            boolean longLine=f.hasFocus() && space>0 &&
                f.getPaint().measureText(f.getText(),0,f.length())>space;
            f.setHorizontallyScrolling(longLine);
        };
        f.setOnFocusChangeListener((v,on)->{
            v.setBackground(shape(on?s.soft:s.fill,14,on?s.primary:s.line));
            scrollIfLong.run();
        });
        f.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{if(r-l!=or-ol)scrollIfLong.run();});
        watch(f,()->{clearError();scrollIfLong.run();});return f;
    }
    void confirm(int icon,String title,String msg,String accept,boolean danger,Runnable proceed){
        StudioSheet ask=new StudioSheet(owner,icon,title);ask.note(msg);
        ask.footer(accept,()->ask.commit(proceed),danger);ask.show();
    }
}
