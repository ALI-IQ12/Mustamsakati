// Only the OpenCV contour operations used by the v4 LocalVision detector.
// RGB pixels come straight from Rust. No Android Bitmap or image codecs.
#include <jni.h>
#include <opencv2/core.hpp>
#include <opencv2/imgproc.hpp>
#include <vector>

namespace {
void collect(cv::Mat &mask, std::vector<jint> &out) {
    std::vector<std::vector<cv::Point>> contours;
    cv::Mat hierarchy;
    cv::findContours(mask, contours, hierarchy, cv::RETR_LIST, cv::CHAIN_APPROX_SIMPLE);
    std::vector<cv::Point2f> curve, polygon;
    for (const auto &contour : contours) {
        const double area = cv::contourArea(contour) / mask.total();
        if (area < .032 || area > .985) continue;
        curve.assign(contour.begin(), contour.end());
        const double length = cv::arcLength(curve, true);
        for (double eps : {.016, .032, .05}) {
            cv::approxPolyDP(curve, polygon, length * eps, true);
            if (polygon.size() != 4) continue;
            for (const auto &p : polygon) {
                out.push_back(static_cast<jint>(p.x));
                out.push_back(static_cast<jint>(p.y));
            }
            // Same per-pass stop condition as v4.
            if (out.size() >= 96 * 8) return;
            break;
        }
    }
}
}

extern "C" JNIEXPORT jintArray JNICALL
Java_iq_mustamsakati_rebuild_NativeEdges_coordinates(JNIEnv *env, jclass,
        jbyteArray rgb, jint w, jint h) {
    if (!rgb || w < 36 || h < 36 || w > 700 || h > 700 ||
        env->GetArrayLength(rgb) != w * h * 3) return nullptr;
    try {
        cv::Mat src(h,w,CV_8UC3), gray, mask;
        env->GetByteArrayRegion(rgb,0,w*h*3,reinterpret_cast<jbyte*>(src.data));
        if (env->ExceptionCheck()) return nullptr;
        cv::cvtColor(src,gray,cv::COLOR_RGB2GRAY);
        cv::GaussianBlur(gray,gray,cv::Size(5,5),0);
        const cv::Mat kernel(3,3,CV_8UC1,cv::Scalar(1));
        std::vector<jint> out;
        for (int threshold : {16,45,94}) {
            cv::Canny(gray,mask,.4 * threshold,threshold);
            cv::morphologyEx(mask,mask,cv::MORPH_CLOSE,kernel);
            collect(mask,out);
        }
        for (int mode : {cv::THRESH_BINARY,cv::THRESH_BINARY_INV}) {
            cv::threshold(gray,mask,0,255,mode | cv::THRESH_OTSU);
            collect(mask,out);
        }
        cv::adaptiveThreshold(gray,mask,255,cv::ADAPTIVE_THRESH_GAUSSIAN_C,cv::THRESH_BINARY,35,5);
        collect(mask,out);
        const auto count=static_cast<jsize>(out.size());
        jintArray result=env->NewIntArray(count);
        if (result && count) env->SetIntArrayRegion(result,0,count,out.data());
        return result;
    } catch (...) {
        // Java retains the built-in line detector if a native pass fails.
        return nullptr;
    }
}
