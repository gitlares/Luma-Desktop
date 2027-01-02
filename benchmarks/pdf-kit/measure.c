/* Disposable ABI measurement only. Inputs must be the supplied Letter fixtures.
 * Build each backend separately. No runtime code or binary is shipped with Luma. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>
#if MU
#include <mupdf/fitz.h>
#elif PDFIUM
extern void FPDF_InitLibrary(void), FPDF_DestroyLibrary(void);
extern void *FPDF_LoadDocument(const char *,const char *), *FPDF_LoadPage(void *,int);
extern void *FPDFBitmap_CreateEx(int,int,int,void *,int);
extern void FPDF_RenderPageBitmap(void *,void *,int,int,int,int,int,int);
extern void FPDFBitmap_Destroy(void *), FPDF_ClosePage(void *), FPDF_CloseDocument(void *);
#else
extern void *poppler_document_new_from_file(const char *,const char *,void **);
extern void *poppler_document_get_page(void *,int);
extern void poppler_page_render(void *,void *),g_object_unref(void *);
extern void *cairo_image_surface_create_for_data(unsigned char *,int,int,int,int);
extern void *cairo_create(void *);
extern void cairo_scale(void *,double,double),cairo_surface_flush(void *),cairo_destroy(void *),cairo_surface_destroy(void *);
extern int cairo_status(void *);
#endif
static double ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC,&t);
    return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}
int main(int argc,char **argv) {
    assert(argc==4);
    int n=atoi(argv[2]), z=atoi(argv[3]);
    assert((n==1 || n==10) && (z==1 || z==2));
    int w=612*z,h=792*z;
    double start=ms();
#if MU
    fz_context *ctx=fz_new_context(NULL,NULL,FZ_STORE_DEFAULT);
    assert(ctx);
    fz_register_document_handlers(ctx);
    fz_document *doc=fz_open_document(ctx,argv[1]);
#elif PDFIUM
    FPDF_InitLibrary();
    void *doc=FPDF_LoadDocument(argv[1],NULL);
#else
    char uri[4096];
    assert(snprintf(uri,sizeof uri,"file://%s",argv[1]) < (int)sizeof uri);
    void *doc=poppler_document_new_from_file(uri,NULL,NULL);
#endif
    assert(doc);
    unsigned char *buf=malloc(4*w*h);
    assert(buf);
    for(int i=0;i<n;i++) {
        memset(buf,255,4*w*h);
#if MU
        fz_pixmap *pix=fz_new_pixmap_with_data(ctx,fz_device_bgr(ctx),w,h,NULL,1,w*4,buf);
        fz_device *dev=fz_new_draw_device(ctx,fz_identity,pix);
        fz_page *page=fz_load_page(ctx,doc,i);
        fz_run_page(ctx,page,dev,fz_scale(z,z),NULL);
        fz_close_device(ctx,dev);
        fz_drop_device(ctx,dev);
        fz_drop_page(ctx,page);
        fz_drop_pixmap(ctx,pix);
#elif PDFIUM
        void *page=FPDF_LoadPage(doc,i);
        void *bitmap=FPDFBitmap_CreateEx(w,h,4,buf,w*4);
        assert(page && bitmap);
        FPDF_RenderPageBitmap(bitmap,page,0,0,w,h,0,0);
        FPDFBitmap_Destroy(bitmap);
        FPDF_ClosePage(page);
#else
        void *page=poppler_document_get_page(doc,i);
        assert(page);
        void *surface=cairo_image_surface_create_for_data(buf,0,w,h,w*4);
        void *cr=cairo_create(surface);
        cairo_scale(cr,z,z);
        poppler_page_render(page,cr);
        cairo_surface_flush(surface);
        assert(cairo_status(cr)==0);
        cairo_destroy(cr);
        cairo_surface_destroy(surface);
        g_object_unref(page);
#endif
        if(!i) {printf("%.6f\n",ms()-start); fflush(stdout);}
    }
    printf("%.6f\n",ms()-start);
    fflush(stdout);
    if(getenv("DUMP")) assert(fwrite(buf,4,w*h,stdout)==(size_t)w*h);
    if(getenv("HOLD")) getchar();
    free(buf);
#if MU
    fz_drop_document(ctx,doc);
    fz_drop_context(ctx);
#elif PDFIUM
    FPDF_CloseDocument(doc);
    FPDF_DestroyLibrary();
#else
    g_object_unref(doc);
#endif
}
