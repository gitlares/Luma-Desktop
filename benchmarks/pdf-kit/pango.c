/* Measurement of shared libraries in Ubuntu, with identical baseline positions. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
extern void *cairo_pdf_surface_create(const char *,double,double), *cairo_create(void *);
extern void cairo_surface_finish(void *),cairo_destroy(void *),cairo_surface_destroy(void *);
extern void cairo_move_to(void *,double,double),cairo_show_page(void *);
extern int cairo_status(void *),cairo_surface_status(void *);
extern void *pango_cairo_create_layout(void *),*pango_font_description_from_string(const char *);
extern void pango_layout_set_font_description(void *,void *),pango_layout_set_text(void *,const char *,int);
extern int pango_layout_get_baseline(void *);
extern void pango_cairo_show_layout(void *,void *),pango_font_description_free(void *),g_object_unref(void *);
int main(int argc,char **argv) {
    assert(argc==2);
    int count=atoi(argv[1]);
    void *surface=cairo_pdf_surface_create("pango.pdf",612,792);
    void *cr=cairo_create(surface), *layout=pango_cairo_create_layout(cr);
    void *font=pango_font_description_from_string("DejaVu Sans 10px");
    pango_layout_set_font_description(layout,font);
    for(int p=1;p<=count;p++){
        for(int i=1;i<=48;i++){
            char s[256];
            snprintf(s,sizeof s,"%03d / %02d    Luma Desktop    Información y edición    Águila    Αθήνα    123,45 €",p,i);
            pango_layout_set_text(layout,s,-1);
            cairo_move_to(cr,40,40+14*i-pango_layout_get_baseline(layout)/1024.);
            pango_cairo_show_layout(cr,layout);
        }
        cairo_show_page(cr);
    }
    assert(!cairo_status(cr));
    pango_font_description_free(font);
    g_object_unref(layout);
    cairo_destroy(cr);
    cairo_surface_finish(surface);
    assert(!cairo_surface_status(surface));
    cairo_surface_destroy(surface);
}
