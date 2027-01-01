import { defineCollection } from 'astro:content';
import { z } from 'astro/zod';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';

export const collections = {
  docs: defineCollection({
    loader: docsLoader(),
    schema: docsSchema({
      extend: z.object({
        /** Where the feature of the page works, shown below the title. */
        systems: z.array(z.enum(['macOS', 'Windows', 'Linux'])).optional(),
        /** Whether free mode has it. On Linux everything is free. */
        needs: z.enum(['free', 'full']).optional(),
      }),
    }),
  }),
};
